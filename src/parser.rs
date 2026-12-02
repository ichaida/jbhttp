use crate::error::{JbHttpError, Result};
use crate::model::*;
use indexmap::IndexMap;
use std::path::Path;
use std::time::Duration;

/// Parse a `.http` or `.rest` file from disk.
pub fn parse_file(path: &Path) -> Result<HttpFile> {
    let content = std::fs::read_to_string(path).map_err(|source| JbHttpError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut file = parse_str(&content)?;
    file.path = Some(path.to_path_buf());
    Ok(file)
}

/// Parse `.http` / `.rest` source text into an [`HttpFile`].
pub fn parse_str(input: &str) -> Result<HttpFile> {
    let normalized = input.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();

    let sections = split_into_sections(&lines);
    let mut file = HttpFile::default();
    let mut request_counter: usize = 0;
    let mut seen_names: IndexMap<String, usize> = IndexMap::new();

    for section in sections {
        parse_section(&section, &mut file, &mut request_counter, &mut seen_names)?;
    }

    Ok(file)
}

struct RawSection<'a> {
    separator_title: Option<String>,
    lines: Vec<(usize, &'a str)>,
}

/// Split lines into `###`-delimited sections without splitting inside `{% ... %}` script blocks.
fn split_into_sections<'a>(lines: &[&'a str]) -> Vec<RawSection<'a>> {
    let mut sections = Vec::new();
    let mut current_lines: Vec<(usize, &'a str)> = Vec::new();
    let mut current_title: Option<String> = None;
    let mut in_script_block = false;

    for (idx, &line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        let trimmed = line.trim();

        if !in_script_block && trimmed.starts_with("###") {
            if !current_lines.is_empty() || current_title.is_some() {
                sections.push(RawSection {
                    separator_title: current_title.take(),
                    lines: std::mem::take(&mut current_lines),
                });
            }
            let title = trimmed.trim_start_matches('#').trim();
            current_title = if title.is_empty() {
                None
            } else {
                Some(title.to_string())
            };
            continue;
        }

        // Track {% ... %} script block nesting so ### inside JS strings doesn't split
        if !in_script_block
            && (trimmed.starts_with("< {%")
                || trimmed.starts_with("> {%")
                || trimmed.starts_with("={%"))
        {
            if !trimmed.contains("%}") {
                in_script_block = true;
            }
        } else if in_script_block && trimmed.contains("%}") {
            in_script_block = false;
        }

        current_lines.push((line_no, line));
    }

    if !current_lines.is_empty() || current_title.is_some() {
        sections.push(RawSection {
            separator_title: current_title,
            lines: current_lines,
        });
    }

    sections
}

fn parse_section(
    section: &RawSection<'_>,
    file: &mut HttpFile,
    request_counter: &mut usize,
    seen_names: &mut IndexMap<String, usize>,
) -> Result<()> {
    let mut directives = Directives::default();
    let mut local_vars: IndexMap<String, String> = IndexMap::new();
    let mut pre_scripts: Vec<ScriptSource> = Vec::new();
    let mut i = 0usize;
    let lines = &section.lines;

    // Build raw source text for this section (including ### header if present)
    let mut raw_source = String::new();
    if let Some(title) = &section.separator_title {
        raw_source.push_str("### ");
        raw_source.push_str(title);
        raw_source.push('\n');
    }
    for (_, l) in lines {
        raw_source.push_str(l);
        raw_source.push('\n');
    }

    // Phase 1: Prologue (comments, directives, @var = value, ={% %}, import, run, pre-scripts)
    while i < lines.len() {
        let (line_no, line) = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // File-wide script block: ={% ... %}
        if trimmed.starts_with("={%") {
            let (script, next_i) = consume_inline_script(lines, i, "={%")?;
            file.file_scripts.push(script);
            i = next_i;
            continue;
        }

        // Pre-request inline script: < {% ... %}
        if trimmed.starts_with("< {%") {
            let (script, next_i) = consume_inline_script(lines, i, "< {%")?;
            pre_scripts.push(ScriptSource::Inline(script));
            i = next_i;
            continue;
        }

        // Pre-request external script: < path/to/script.js
        if let Some(rest) = trimmed.strip_prefix("< ") {
            let path = rest.trim();
            if !path.is_empty() {
                pre_scripts.push(ScriptSource::File(path.to_string()));
            }
            i += 1;
            continue;
        }

        // Comments and directives (# or //)
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            let comment_body = if let Some(rest) = trimmed.strip_prefix("//") {
                rest.trim()
            } else {
                trimmed.trim_start_matches('#').trim()
            };
            parse_directive(comment_body, line_no, &mut directives)?;
            i += 1;
            continue;
        }

        // In-place variable: @name = value
        if let Some((k, v)) = parse_variable_decl(trimmed) {
            local_vars.insert(k, v);
            i += 1;
            continue;
        }

        // import ./other.http
        if let Some(rest) = trimmed.strip_prefix("import ") {
            let target = rest.trim();
            if !target.is_empty() {
                file.imports.push(target.to_string());
                i += 1;
                continue;
            }
        }

        // run ./other.http or run #ReqName (@var=val)
        if let Some(rest) = trimmed.strip_prefix("run ") {
            let run_dir = parse_run_directive(line_no, rest.trim(), trimmed)?;
            file.items.push(FileItem::Run(run_dir));
            i += 1;
            continue;
        }

        // Anything else is the start of the request line
        break;
    }

    // If there's no request line in this section, promote any @var declarations to file-level variables
    if i >= lines.len() {
        for (k, v) in local_vars {
            file.variables.insert(k, v);
        }
        return Ok(());
    }

    // Phase 2: Request line (+ indented multi-line URL/query continuation)
    let (req_line_no, req_line_raw) = lines[i];
    let (protocol, method, mut url, mut http_version) =
        parse_request_line(req_line_no, req_line_raw.trim())?;
    i += 1;

    // Indented continuation lines for multi-line URLs / query parameters
    while i < lines.len() {
        let (_, next_line) = lines[i];
        let is_indented = next_line.starts_with(' ') || next_line.starts_with('\t');
        let next_trimmed = next_line.trim();
        if is_indented
            && !next_trimmed.is_empty()
            && !next_trimmed.starts_with('#')
            && !next_trimmed.starts_with("//")
            && (next_trimmed.starts_with('?')
                || next_trimmed.starts_with('&')
                || next_trimmed.starts_with('/')
                || !looks_like_header(next_trimmed))
        {
            // Check if the continuation line ends with an HTTP version
            let (part, maybe_ver) = split_trailing_http_version(next_trimmed);
            url.push_str(part);
            if maybe_ver.is_some() {
                http_version = maybe_ver;
            }
            i += 1;
        } else {
            break;
        }
    }

    // Phase 3: Headers
    let mut headers: Vec<Header> = Vec::new();
    while i < lines.len() {
        let (_, line) = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            break;
        }

        // Stop if we hit a trailer or input file redirection immediately without blank line
        if trimmed.starts_with("> {%")
            || trimmed.starts_with(">>!")
            || trimmed.starts_with(">> ")
            || is_external_response_handler(trimmed)
            || trimmed.starts_with("< ")
            || trimmed.starts_with("<@ ")
        {
            break;
        }

        // Skip comments between headers
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            i += 1;
            continue;
        }

        if let Some((name, value)) = line.split_once(':') {
            let h_name = name.trim();
            if !h_name.is_empty() && !h_name.contains(' ') {
                headers.push(Header {
                    name: h_name.to_string(),
                    value: value.trim().to_string(),
                });
                i += 1;
                continue;
            }
        }

        // Not a header — treat as start of body
        break;
    }

    // Phase 4: Body, response handlers (> {% %}, > script.js), and output redirects (>>, >>!)
    let mut body_lines: Vec<&str> = Vec::new();
    let mut response_handlers: Vec<ScriptSource> = Vec::new();
    let mut output_redirect: Option<OutputRedirect> = None;

    while i < lines.len() {
        let (_, line) = lines[i];
        let trimmed = line.trim();

        // Inline response handler: > {% ... %}
        if trimmed.starts_with("> {%") {
            let (script, next_i) = consume_inline_script(lines, i, "> {%")?;
            response_handlers.push(ScriptSource::Inline(script));
            i = next_i;
            continue;
        }

        // Output redirection: >>! path or >> path
        if let Some(rest) = trimmed.strip_prefix(">>!") {
            let path = rest.trim();
            if !path.is_empty() {
                output_redirect = Some(OutputRedirect {
                    path: path.to_string(),
                    overwrite: true,
                });
                i += 1;
                continue;
            }
        }
        if let Some(rest) = trimmed.strip_prefix(">> ") {
            let path = rest.trim();
            if !path.is_empty() {
                output_redirect = Some(OutputRedirect {
                    path: path.to_string(),
                    overwrite: false,
                });
                i += 1;
                continue;
            }
        }

        // External response handler: > path/to/handler.js
        if is_external_response_handler(trimmed) {
            if let Some(rest) = trimmed.strip_prefix("> ") {
                response_handlers.push(ScriptSource::File(rest.trim().to_string()));
                i += 1;
                continue;
            }
        }

        body_lines.push(line);
        i += 1;
    }

    let body = build_request_body(protocol, &headers, &body_lines);

    // Assign positional index and canonical name
    *request_counter += 1;
    let index = *request_counter;
    let base_name = directives
        .name
        .clone()
        .or_else(|| section.separator_title.clone())
        .unwrap_or_else(|| format!("#{index}"));

    let count = seen_names.entry(base_name.clone()).or_insert(0);
    *count += 1;
    let name = if *count == 1 {
        base_name
    } else {
        format!("{base_name} #{index}")
    };

    // File-level variables from the first section before any request stay on `file.variables`
    // only if there were no requests yet and this section also had declarations? No, keep local_vars
    // on the request AND also promote into file.variables if there were prior requests?
    // In JetBrains HTTP Client, `@var = value` at the top of a file applies to all subsequent requests.
    // Let's keep them in `local_variables` AND if `index == 1` and section had no `###`, also copy to `file.variables`.
    if index == 1 && section.separator_title.is_none() {
        for (k, v) in &local_vars {
            file.variables.insert(k.clone(), v.clone());
        }
    }

    file.items.push(FileItem::Request(HttpRequest {
        index,
        name,
        line: req_line_no,
        protocol,
        method,
        url,
        http_version,
        headers,
        body,
        directives,
        local_variables: local_vars,
        pre_scripts,
        response_handlers,
        output_redirect,
        raw_source: raw_source.trim_end().to_string(),
    }));

    Ok(())
}

fn consume_inline_script(
    lines: &[(usize, &str)],
    start_idx: usize,
    prefix: &str,
) -> Result<(String, usize)> {
    let (start_line_no, first_line) = lines[start_idx];
    let trimmed = first_line.trim();
    let after_open = trimmed
        .strip_prefix(prefix)
        .unwrap_or(trimmed);

    // Single-line script: > {% client.log("hi"); %}
    if let Some(end_pos) = after_open.find("%}") {
        let code = after_open[..end_pos].trim().to_string();
        return Ok((code, start_idx + 1));
    }

    let mut code = String::new();
    if !after_open.trim().is_empty() {
        code.push_str(after_open);
        code.push('\n');
    }

    let mut idx = start_idx + 1;
    while idx < lines.len() {
        let (_, line) = lines[idx];
        if let Some(end_pos) = line.find("%}") {
            let before_close = &line[..end_pos];
            if !before_close.trim().is_empty() {
                code.push_str(before_close);
            }
            return Ok((code.trim().to_string(), idx + 1));
        }
        code.push_str(line);
        code.push('\n');
        idx += 1;
    }

    Err(JbHttpError::Parse {
        line: start_line_no,
        message: format!("Unclosed inline script block starting with '{prefix}'"),
    })
}

fn parse_directive(comment: &str, line_no: usize, directives: &mut Directives) -> Result<()> {
    let trimmed = comment.trim();
    if !trimmed.starts_with('@') {
        return Ok(());
    }

    if let Some(rest) = trimmed.strip_prefix("@name") {
        let val = rest.trim().trim_start_matches('=').trim();
        if !val.is_empty() {
            directives.name = Some(val.to_string());
        }
        return Ok(());
    }

    if trimmed == "@no-redirect" || trimmed.starts_with("@no-redirect ") {
        directives.no_redirect = true;
        return Ok(());
    }

    if trimmed == "@no-cookie-jar" || trimmed.starts_with("@no-cookie-jar ") {
        directives.no_cookie_jar = true;
        return Ok(());
    }

    if trimmed == "@no-log" || trimmed.starts_with("@no-log ") {
        directives.no_log = true;
        return Ok(());
    }

    if trimmed == "@no-auto-encoding" || trimmed.starts_with("@no-auto-encoding ") {
        directives.no_auto_encoding = true;
        return Ok(());
    }

    if let Some(rest) = trimmed.strip_prefix("@timeout") {
        let val = rest.trim();
        if !val.is_empty() {
            directives.timeout = Some(parse_duration_spec(val, line_no)?);
        }
        return Ok(());
    }

    if let Some(rest) = trimmed.strip_prefix("@connection-timeout") {
        let val = rest.trim();
        if !val.is_empty() {
            directives.connection_timeout = Some(parse_duration_spec(val, line_no)?);
        }
        return Ok(());
    }

    if let Some(rest) = trimmed.strip_prefix("@prompt") {
        let rest = rest.trim();
        if !rest.is_empty() {
            let mut parts = rest.splitn(2, char::is_whitespace);
            let var = parts.next().unwrap().trim().to_string();
            let desc = parts
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            directives.prompts.push(PromptDirective {
                variable: var,
                description: desc,
            });
        }
        return Ok(());
    }

    Ok(())
}

/// Parse JetBrains duration specs like `600`, `30 s`, `2 m`, `500 ms`, `10s`.
pub fn parse_duration_spec(spec: &str, line_no: usize) -> Result<Duration> {
    let s = spec.trim();
    let num_end = s
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(s.len());
    let num_str = &s[..num_end];
    let unit = s[num_end..].trim().to_ascii_lowercase();

    let value: u64 = num_str.parse().map_err(|_| JbHttpError::Parse {
        line: line_no,
        message: format!("Invalid timeout duration: '{spec}'"),
    })?;

    match unit.as_str() {
        "" | "s" | "sec" | "secs" | "seconds" => Ok(Duration::from_secs(value)),
        "ms" | "millis" => Ok(Duration::from_millis(value)),
        "m" | "min" | "mins" | "minutes" => Ok(Duration::from_secs(value * 60)),
        _ => Err(JbHttpError::Parse {
            line: line_no,
            message: format!("Unknown duration unit '{unit}' in '{spec}'"),
        }),
    }
}

fn parse_variable_decl(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix('@')?;
    let (name, value) = rest.split_once('=')?;
    let name = name.trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return None;
    }
    Some((name.to_string(), value.trim().to_string()))
}

fn parse_run_directive(line_no: usize, rest: &str, raw: &str) -> Result<RunDirective> {
    let (target_part, overrides_part) = if let Some(paren_start) = rest.find('(') {
        let paren_end = rest.rfind(')').ok_or_else(|| JbHttpError::Parse {
            line: line_no,
            message: format!("Unclosed '(' in run directive: '{raw}'"),
        })?;
        (
            rest[..paren_start].trim(),
            Some(rest[paren_start + 1..paren_end].trim()),
        )
    } else {
        (rest.trim(), None)
    };

    if target_part.is_empty() {
        return Err(JbHttpError::Parse {
            line: line_no,
            message: "Empty target in run directive".to_string(),
        });
    }

    let target = if let Some(named) = target_part.strip_prefix('#') {
        RunTarget::NamedRequest(named.trim().to_string())
    } else {
        RunTarget::File(target_part.to_string())
    };

    let mut overrides = IndexMap::new();
    if let Some(ov) = overrides_part {
        for pair in ov.split(',') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            let pair = pair.strip_prefix('@').unwrap_or(pair);
            if let Some((k, v)) = pair.split_once('=') {
                overrides.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }

    Ok(RunDirective {
        line: line_no,
        target,
        overrides,
        raw: raw.to_string(),
    })
}

fn parse_request_line(
    line_no: usize,
    line: &str,
) -> Result<(Protocol, String, String, Option<HttpVersion>)> {
    let (without_version, http_version) = split_trailing_http_version(line);
    let without_version = without_version.trim();

    if without_version.is_empty() {
        return Err(JbHttpError::Parse {
            line: line_no,
            message: "Empty request line".to_string(),
        });
    }

    let mut parts = without_version.splitn(2, char::is_whitespace);
    let first = parts.next().unwrap();
    let second = parts.next().map(|s| s.trim()).filter(|s| !s.is_empty());

    match second {
        Some(url) if is_method_token(first) => {
            let protocol = match first {
                "GRAPHQL" => Protocol::GraphQl,
                "WEBSOCKET" => Protocol::WebSocket,
                _ => Protocol::Http,
            };
            Ok((protocol, first.to_string(), url.to_string(), http_version))
        }
        None => {
            // Short GET form (or ws:// short form): method omitted
            let protocol = if first.starts_with("ws://") || first.starts_with("wss://") {
                Protocol::WebSocket
            } else {
                Protocol::Http
            };
            let method = if protocol == Protocol::WebSocket {
                "WEBSOCKET".to_string()
            } else {
                "GET".to_string()
            };
            Ok((protocol, method, first.to_string(), http_version))
        }
        Some(_) => {
            // URL with spaces? Treat whole line as short GET URL
            Ok((
                Protocol::Http,
                "GET".to_string(),
                without_version.to_string(),
                http_version,
            ))
        }
    }
}

fn is_method_token(token: &str) -> bool {
    !token.is_empty()
        && !token.contains("://")
        && !token.starts_with("{{")
        && !token.starts_with('/')
        && token
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-')
        && token.chars().next().unwrap().is_ascii_uppercase()
}

fn split_trailing_http_version(s: &str) -> (&str, Option<HttpVersion>) {
    let trimmed = s.trim_end();
    if let Some(rest) = trimmed.strip_suffix("HTTP/2 (Prior Knowledge)") {
        if rest.is_empty() || rest.ends_with(char::is_whitespace) {
            return (rest.trim_end(), Some(HttpVersion::Http2PriorKnowledge));
        }
    }
    if let Some(rest) = trimmed.strip_suffix("HTTP/2.0") {
        if rest.is_empty() || rest.ends_with(char::is_whitespace) {
            return (rest.trim_end(), Some(HttpVersion::Http2));
        }
    }
    if let Some(rest) = trimmed.strip_suffix("HTTP/2") {
        if rest.is_empty() || rest.ends_with(char::is_whitespace) {
            return (rest.trim_end(), Some(HttpVersion::Http2));
        }
    }
    if let Some(rest) = trimmed.strip_suffix("HTTP/1.1") {
        if rest.is_empty() || rest.ends_with(char::is_whitespace) {
            return (rest.trim_end(), Some(HttpVersion::Http11));
        }
    }
    if let Some(rest) = trimmed.strip_suffix("HTTP/1.0") {
        if rest.is_empty() || rest.ends_with(char::is_whitespace) {
            return (rest.trim_end(), Some(HttpVersion::Http11));
        }
    }
    (trimmed, None)
}

fn looks_like_header(trimmed: &str) -> bool {
    if let Some((name, _)) = trimmed.split_once(':') {
        let name = name.trim();
        !name.is_empty()
            && !name.contains(' ')
            && !name.contains('?')
            && !name.contains('&')
            && !name.contains('/')
    } else {
        false
    }
}

fn is_external_response_handler(trimmed: &str) -> bool {
    if let Some(rest) = trimmed.strip_prefix("> ") {
        let path = rest.trim();
        !path.is_empty()
            && !path.starts_with("{%")
            && !path.contains('<')
            && !path.contains('>')
            && (path.ends_with(".js")
                || path.ends_with(".mjs")
                || path.ends_with(".ts")
                || path.starts_with("./")
                || path.starts_with("../")
                || path.starts_with('/'))
    } else {
        false
    }
}

fn build_request_body(
    protocol: Protocol,
    headers: &[Header],
    body_lines: &[&str],
) -> RequestBody {
    // Trim leading & trailing completely blank lines
    let mut start = 0;
    while start < body_lines.len() && body_lines[start].trim().is_empty() {
        start += 1;
    }
    let mut end = body_lines.len();
    while end > start && body_lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let slice = &body_lines[start..end];

    if slice.is_empty() {
        return RequestBody::Empty;
    }

    // WebSocket message framing (=== and === wait-for-server)
    if protocol == Protocol::WebSocket {
        return RequestBody::WebSocket(parse_websocket_body(slice));
    }

    // GraphQL body (query + optional JSON variables block)
    if protocol == Protocol::GraphQl {
        return parse_graphql_body(slice);
    }

    // Single-line input file redirection: < ./file.json or <@ ./file.json
    if slice.len() == 1 {
        let line = slice[0].trim();
        if let Some(path) = line.strip_prefix("<@ ") {
            return RequestBody::File {
                path: path.trim().to_string(),
                substitute_vars: true,
            };
        }
        if let Some(path) = line.strip_prefix("< ") {
            return RequestBody::File {
                path: path.trim().to_string(),
                substitute_vars: false,
            };
        }
    }

    // Multipart form-data
    if let Some(boundary) = extract_multipart_boundary(headers) {
        if let Some(parts) = parse_multipart_body(&boundary, slice) {
            return RequestBody::Multipart { boundary, parts };
        }
    }

    RequestBody::Text(slice.join("\n"))
}

fn parse_websocket_body(lines: &[&str]) -> Vec<WsAction> {
    let mut actions = Vec::new();
    let mut buf: Vec<&str> = Vec::new();

    let flush = |buf: &mut Vec<&str>, actions: &mut Vec<WsAction>| {
        let joined = buf.join("\n").trim().to_string();
        if !joined.is_empty() {
            actions.push(WsAction::Send(joined));
        }
        buf.clear();
    };

    for &line in lines {
        let trimmed = line.trim();
        if trimmed == "=== wait-for-server" {
            flush(&mut buf, &mut actions);
            actions.push(WsAction::WaitForServer);
        } else if trimmed == "===" {
            flush(&mut buf, &mut actions);
        } else {
            buf.push(line);
        }
    }
    flush(&mut buf, &mut actions);
    actions
}

fn parse_graphql_body(lines: &[&str]) -> RequestBody {
    let full = lines.join("\n");
    // Look for a blank-line-separated trailing JSON object `{ ... }` representing GraphQL variables.
    // Find the last blank line after which the remainder starts with '{' and parses as a JSON object
    // (or looks like a JSON object with `{{vars}}` inside).
    let mut split_idx: Option<usize> = None;
    for idx in (0..lines.len()).rev() {
        if lines[idx].trim().is_empty() {
            let after: Vec<&str> = lines[idx + 1..].to_vec();
            let after_trimmed = after.join("\n").trim().to_string();
            if after_trimmed.starts_with('{') && after_trimmed.ends_with('}') {
                // Distinguish a GraphQL anonymous query `{ user { id } }` from a JSON object `{"id": 1}`
                if looks_like_json_object(&after_trimmed) {
                    split_idx = Some(idx);
                    break;
                }
            }
        }
    }

    if let Some(idx) = split_idx {
        let query = lines[..idx].join("\n").trim().to_string();
        let variables = lines[idx + 1..].join("\n").trim().to_string();
        RequestBody::GraphQl {
            query,
            variables: Some(variables),
        }
    } else {
        RequestBody::GraphQl {
            query: full.trim().to_string(),
            variables: None,
        }
    }
}

fn looks_like_json_object(s: &str) -> bool {
    if serde_json::from_str::<serde_json::Value>(s)
        .map(|v| v.is_object())
        .unwrap_or(false)
    {
        return true;
    }
    // Could contain {{var}} placeholders inside JSON, e.g. { "id": {{userId}} }
    let inner = s
        .trim()
        .strip_prefix('{')
        .and_then(|x| x.strip_suffix('}'))
        .unwrap_or("")
        .trim();
    inner.is_empty() || inner.starts_with('"')
}

fn extract_multipart_boundary(headers: &[Header]) -> Option<String> {
    for h in headers {
        if h.name.eq_ignore_ascii_case("content-type")
            && h.value.to_ascii_lowercase().contains("multipart/form-data")
        {
            for param in h.value.split(';').skip(1) {
                let param = param.trim();
                if let Some(val) = param
                    .strip_prefix("boundary=")
                    .or_else(|| param.strip_prefix("BOUNDARY="))
                {
                    return Some(val.trim_matches('"').to_string());
                }
            }
        }
    }
    None
}

fn parse_multipart_body(boundary: &str, lines: &[&str]) -> Option<Vec<MultipartPart>> {
    let start_marker = format!("--{boundary}");
    let end_marker = format!("--{boundary}--");

    let mut raw_parts: Vec<Vec<&str>> = Vec::new();
    let mut current: Option<Vec<&str>> = None;

    for &line in lines {
        let trimmed = line.trim();
        if trimmed == end_marker {
            if let Some(part) = current.take() {
                raw_parts.push(part);
            }
            break;
        } else if trimmed == start_marker {
            if let Some(part) = current.take() {
                raw_parts.push(part);
            }
            current = Some(Vec::new());
        } else if let Some(ref mut part) = current {
            part.push(line);
        }
    }

    if raw_parts.is_empty() {
        return None;
    }

    let mut parts = Vec::new();
    for raw in raw_parts {
        let mut p_headers = Vec::new();
        let mut idx = 0;
        while idx < raw.len() {
            let line = raw[idx];
            if line.trim().is_empty() {
                idx += 1;
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                p_headers.push(Header {
                    name: k.trim().to_string(),
                    value: v.trim().to_string(),
                });
                idx += 1;
            } else {
                break;
            }
        }

        let body_text = raw[idx..].join("\n");
        let body_trimmed = body_text.trim();
        let body = if let Some(path) = body_trimmed.strip_prefix("<@ ") {
            MultipartBody::File {
                path: path.trim().to_string(),
                substitute_vars: true,
            }
        } else if let Some(path) = body_trimmed.strip_prefix("< ") {
            MultipartBody::File {
                path: path.trim().to_string(),
                substitute_vars: false,
            }
        } else {
            MultipartBody::Text(body_text)
        };

        parts.push(MultipartPart {
            headers: p_headers,
            body,
        });
    }

    Some(parts)
}
