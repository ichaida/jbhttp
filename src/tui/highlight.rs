use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// Color for HTTP / protocol method badges.
pub fn method_color(method: &str) -> Color {
    match method {
        "GET" => Color::Green,
        "POST" => Color::Yellow,
        "PUT" => Color::Blue,
        "PATCH" => Color::Cyan,
        "DELETE" => Color::Red,
        "HEAD" | "OPTIONS" => Color::DarkGray,
        "GRAPHQL" => Color::Magenta,
        "WEBSOCKET" => Color::LightCyan,
        _ => Color::LightBlue,
    }
}

/// Syntax-highlight a `.http` request block for display in Ratatui.
pub fn highlight_http_source(source: &str) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut in_body = false;
    let mut seen_request_line = false;
    let mut in_script = false;

    for raw in source.lines() {
        let trimmed = raw.trim();

        if trimmed.starts_with("###") {
            lines.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
            )));
            continue;
        }

        if trimmed.starts_with("< {%")
            || trimmed.starts_with("> {%")
            || trimmed.starts_with("={%")
        {
            if !trimmed.contains("%}") {
                in_script = true;
            }
            lines.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default()
                    .fg(Color::LightMagenta)
                    .add_modifier(Modifier::BOLD),
            )));
            continue;
        }

        if in_script {
            if trimmed.contains("%}") {
                in_script = false;
                lines.push(Line::from(Span::styled(
                    raw.to_string(),
                    Style::default()
                        .fg(Color::LightMagenta)
                        .add_modifier(Modifier::BOLD),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    raw.to_string(),
                    Style::default().fg(Color::LightYellow),
                )));
            }
            continue;
        }

        if trimmed.starts_with(">>!") || trimmed.starts_with(">> ") || trimmed.starts_with("> ") {
            lines.push(Line::from(highlight_vars_in_text(
                raw,
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )));
            continue;
        }

        if trimmed == "===" || trimmed == "=== wait-for-server" {
            lines.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            )));
            continue;
        }

        if !in_body && (trimmed.starts_with('#') || trimmed.starts_with("//")) {
            let is_directive = trimmed.contains('@');
            let style = if is_directive {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default().fg(Color::DarkGray)
            };
            lines.push(Line::from(Span::styled(raw.to_string(), style)));
            continue;
        }

        if !seen_request_line && trimmed.starts_with('@') && trimmed.contains('=') {
            if let Some((k, v)) = raw.split_once('=') {
                let mut spans = vec![
                    Span::styled(
                        k.to_string(),
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("=".to_string(), Style::default().fg(Color::DarkGray)),
                ];
                spans.extend(highlight_vars_in_text(v, Style::default().fg(Color::Green)));
                lines.push(Line::from(spans));
                continue;
            }
        }

        if !seen_request_line && !trimmed.is_empty() {
            seen_request_line = true;
            if let Some((first, rest)) = raw.split_once(' ') {
                let m_color = method_color(first.trim());
                let mut spans = vec![
                    Span::styled(
                        first.to_string(),
                        Style::default()
                            .fg(m_color)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(" ".to_string()),
                ];
                spans.extend(highlight_vars_in_text(
                    rest,
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ));
                lines.push(Line::from(spans));
            } else {
                lines.push(Line::from(highlight_vars_in_text(
                    raw,
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )));
            }
            continue;
        }

        if seen_request_line && !in_body {
            if trimmed.is_empty() {
                in_body = true;
                lines.push(Line::from(""));
                continue;
            }
            if raw.starts_with(' ') || raw.starts_with('\t') {
                // Multi-line URL query continuation
                lines.push(Line::from(highlight_vars_in_text(
                    raw,
                    Style::default().fg(Color::White),
                )));
                continue;
            }
            if let Some((name, val)) = raw.split_once(':') {
                let mut spans = vec![
                    Span::styled(name.to_string(), Style::default().fg(Color::Cyan)),
                    Span::styled(":".to_string(), Style::default().fg(Color::DarkGray)),
                ];
                spans.extend(highlight_vars_in_text(val, Style::default().fg(Color::White)));
                lines.push(Line::from(spans));
                continue;
            }
        }

        // Body lines
        if trimmed.starts_with("< ") || trimmed.starts_with("<@ ") {
            lines.push(Line::from(highlight_vars_in_text(
                raw,
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            )));
        } else {
            lines.push(Line::from(highlight_vars_in_text(
                raw,
                Style::default().fg(Color::Gray),
            )));
        }
    }

    lines
}

/// Highlight `{{variable}}` placeholders inside a line while keeping `base_style` for surrounding text.
fn highlight_vars_in_text(text: &str, base_style: Style) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut rest = text;

    while let Some(start) = rest.find("{{") {
        if start > 0 {
            spans.push(Span::styled(rest[..start].to_string(), base_style));
        }
        let after_open = &rest[start..];
        if let Some(end) = after_open.find("}}") {
            let var_tok = &after_open[..end + 2];
            spans.push(Span::styled(
                var_tok.to_string(),
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ));
            rest = &after_open[end + 2..];
        } else {
            spans.push(Span::styled(after_open.to_string(), base_style));
            rest = "";
            break;
        }
    }

    if !rest.is_empty() {
        spans.push(Span::styled(rest.to_string(), base_style));
    }

    spans
}

/// Format & syntax-highlight JSON if valid; otherwise return plain styled lines.
pub fn highlight_response_body(body: &str, content_type: Option<&str>) -> Vec<Line<'static>> {
    let looks_json = content_type
        .map(|ct| ct.to_ascii_lowercase().contains("json"))
        .unwrap_or(false)
        || body.trim_start().starts_with('{')
        || body.trim_start().starts_with('[');

    if looks_json {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
            if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                return highlight_pretty_json(&pretty);
            }
        }
    }

    body.lines()
        .map(|l| Line::from(Span::styled(l.to_string(), Style::default().fg(Color::White))))
        .collect()
}

fn highlight_pretty_json(pretty: &str) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for line in pretty.lines() {
        let mut spans = Vec::new();
        let trimmed = line.trim_start();
        let indent_len = line.len() - trimmed.len();
        if indent_len > 0 {
            spans.push(Span::raw(line[..indent_len].to_string()));
        }

        if let Some((key_part, rest)) = split_json_key(trimmed) {
            spans.push(Span::styled(key_part.to_string(), Style::default().fg(Color::Cyan)));
            spans.push(Span::styled(": ".to_string(), Style::default().fg(Color::DarkGray)));
            spans.extend(highlight_json_value(rest));
        } else {
            spans.extend(highlight_json_value(trimmed));
        }
        out.push(Line::from(spans));
    }
    out
}

fn split_json_key(s: &str) -> Option<(&str, &str)> {
    if !s.starts_with('"') {
        return None;
    }
    let mut escaped = false;
    for (idx, ch) in s.char_indices().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            let after = &s[idx + 1..];
            if let Some(rest) = after.strip_prefix(": ") {
                return Some((&s[..=idx], rest));
            }
            return None;
        }
    }
    None
}

fn highlight_json_value(val: &str) -> Vec<Span<'static>> {
    let (core, trailing_comma) = match val.strip_suffix(',') {
        Some(c) => (c, true),
        None => (val, false),
    };

    let style = if core.starts_with('"') && core.ends_with('"') {
        Style::default().fg(Color::Green)
    } else if core == "true" || core == "false" || core == "null" {
        Style::default()
            .fg(Color::Magenta)
            .add_modifier(Modifier::BOLD)
    } else if core == "{" || core == "}" || core == "[" || core == "]" || core == "{}" || core == "[]" {
        Style::default().fg(Color::DarkGray)
    } else if core.parse::<f64>().is_ok() {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::White)
    };

    let mut spans = vec![Span::styled(core.to_string(), style)];
    if trailing_comma {
        spans.push(Span::styled(",".to_string(), Style::default().fg(Color::DarkGray)));
    }
    spans
}
