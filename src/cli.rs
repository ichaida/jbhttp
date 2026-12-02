use crate::curl::{curl_to_http, request_to_curl};
use crate::env::EnvStore;
use crate::error::{JbHttpError, Result};
use crate::executor::{ExecutionOptions, ExecutionSession};
use crate::model::ExecutionOutcome;
use crate::parser::parse_file;
use crate::tui::run_tui;
use clap::{Parser, Subcommand, ValueEnum};
use colored::Colorize;
use indexmap::IndexMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Parser)]
#[command(
    name = "jbhttp",
    version,
    about = "JetBrains HTTP Client in Rust — CLI runner, library, and Ratatui TUI"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Launch the interactive Ratatui terminal UI (default when no subcommand is given)
    Tui {
        /// Optional .http/.rest file or workspace directory
        path: Option<PathBuf>,
        /// Environment name from http-client.env.json
        #[arg(short = 'e', long = "env")]
        env: Option<String>,
        /// Path to public environment file
        #[arg(long = "env-file")]
        env_file: Option<PathBuf>,
        /// Path to private environment file
        #[arg(short = 'p', long = "private-env-file")]
        private_env_file: Option<PathBuf>,
        /// Allow insecure TLS certificates
        #[arg(short = 'k', long = "insecure")]
        insecure: bool,
    },

    /// Execute one or more .http / .rest files
    Run {
        /// .http or .rest files to execute
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Environment name from http-client.env.json
        #[arg(short = 'e', long = "env")]
        env: Option<String>,
        /// Path to public environment file
        #[arg(long = "env-file")]
        env_file: Option<PathBuf>,
        /// Path to private environment file
        #[arg(short = 'p', long = "private-env-file")]
        private_env_file: Option<PathBuf>,
        /// Run only the request matching this name
        #[arg(short = 'n', long = "name")]
        name: Option<String>,
        /// Run only the request at this 1-based index
        #[arg(short = 'i', long = "index")]
        index: Option<usize>,
        /// Override or define variables (KEY=VALUE), repeatable
        #[arg(long = "var", value_name = "KEY=VALUE")]
        vars: Vec<String>,
        /// Output verbosity level
        #[arg(short = 'L', long = "log-level", value_enum, default_value_t = LogLevel::Basic)]
        log_level: LogLevel,
        /// Allow insecure TLS certificates
        #[arg(short = 'k', long = "insecure")]
        insecure: bool,
        /// Default read timeout in seconds
        #[arg(long = "timeout", default_value_t = 60)]
        timeout: u64,
        /// Resolve variables & scripts without sending network traffic
        #[arg(long = "dry-run")]
        dry_run: bool,
        /// Disable cookie jar loading and persistence
        #[arg(long = "no-cookies")]
        no_cookies: bool,
        /// Disable request history logging
        #[arg(long = "no-history")]
        no_history: bool,
        /// Output machine-readable report format
        #[arg(long = "report", value_enum)]
        report: Option<ReportFormat>,
        /// Reveal private environment secrets and OAuth2 tokens in verbose/JSON output
        #[arg(long = "show-secrets")]
        show_secrets: bool,
    },

    /// List requests defined in a .http / .rest file
    List {
        /// Path to .http or .rest file
        file: PathBuf,
    },

    /// Validate .http / .rest syntax and check for unresolved variables
    Validate {
        /// .http or .rest files to validate
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Environment name to validate variables against
        #[arg(short = 'e', long = "env")]
        env: Option<String>,
        /// Path to public environment file
        #[arg(long = "env-file")]
        env_file: Option<PathBuf>,
        /// Path to private environment file
        #[arg(short = 'p', long = "private-env-file")]
        private_env_file: Option<PathBuf>,
    },

    /// Convert a cURL command into JetBrains .http syntax
    FromCurl {
        /// The cURL command (passed as one string or multiple shell tokens)
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Export a request from a .http file into an equivalent cURL command
    ToCurl {
        /// Path to .http or .rest file
        file: PathBuf,
        /// Request name to export
        #[arg(short = 'n', long = "name")]
        name: Option<String>,
        /// 1-based request index to export (defaults to 1)
        #[arg(short = 'i', long = "index")]
        index: Option<usize>,
        /// Environment name for variable interpolation
        #[arg(short = 'e', long = "env")]
        env: Option<String>,
        /// Path to public environment file
        #[arg(long = "env-file")]
        env_file: Option<PathBuf>,
        /// Path to private environment file
        #[arg(short = 'p', long = "private-env-file")]
        private_env_file: Option<PathBuf>,
        /// Reveal private environment secrets instead of redacting them in exported cURL
        #[arg(long = "show-secrets")]
        show_secrets: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LogLevel {
    Basic,
    Headers,
    Verbose,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ReportFormat {
    Json,
    Junit,
}

/// Run the parsed CLI command and return process exit code (0 = success, 1 = failures).
pub async fn run_cli(cli: Cli) -> Result<i32> {
    match cli.command {
        None => {
            run_tui(None, None, None, None, false).await?;
            Ok(0)
        }
        Some(Commands::Tui {
            path,
            env,
            env_file,
            private_env_file,
            insecure,
        }) => {
            run_tui(
                path,
                env,
                env_file.as_deref(),
                private_env_file.as_deref(),
                insecure,
            )
            .await?;
            Ok(0)
        }
        Some(Commands::Run {
            files,
            env,
            env_file,
            private_env_file,
            name,
            index,
            vars,
            log_level,
            insecure,
            timeout,
            dry_run,
            no_cookies,
            no_history,
            report,
            show_secrets,
        }) => {
            let cli_vars = parse_cli_vars(&vars)?;
            let first_dir = files
                .first()
                .and_then(|p| p.parent())
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

            let env_store = EnvStore::load(
                &first_dir,
                env_file.as_deref(),
                private_env_file.as_deref(),
            )?;

            let options = ExecutionOptions {
                env_name: env,
                cli_vars,
                insecure,
                default_timeout: Duration::from_secs(timeout),
                use_cookies: !no_cookies,
                save_history: !no_history,
                dry_run,
                project_root: std::env::current_dir().unwrap_or(first_dir),
                ..ExecutionOptions::default()
            };

            let mut session = ExecutionSession::new(options, env_store);
            let mut all_outcomes = Vec::new();

            for path in &files {
                let http_file = parse_file(path)?;
                let outcomes = session
                    .execute_file(&http_file, name.as_deref(), index)
                    .await?;
                all_outcomes.extend(outcomes);
            }

            let secrets = if show_secrets {
                Vec::new()
            } else {
                session.all_secrets()
            };
            let display_outcomes: Vec<ExecutionOutcome> = all_outcomes
                .iter()
                .map(|o| crate::redact::redact_outcome(o, &secrets))
                .collect();

            match report {
                Some(ReportFormat::Json) => {
                    println!("{}", serde_json::to_string_pretty(&display_outcomes)?);
                }
                Some(ReportFormat::Junit) => {
                    println!("{}", render_junit_xml(&display_outcomes));
                }
                None => {
                    for o in &display_outcomes {
                        print_outcome(o, log_level);
                    }
                    print_summary(&display_outcomes);
                }
            }

            let any_failed = all_outcomes.iter().any(|o| !o.is_success());
            Ok(if any_failed { 1 } else { 0 })
        }
        Some(Commands::List { file }) => {
            let parsed = parse_file(&file)?;
            let reqs = parsed.requests();
            if reqs.is_empty() {
                println!("No requests found in {}", file.display());
                return Ok(0);
            }
            for req in reqs {
                let mut tags = Vec::new();
                if req.directives.no_redirect {
                    tags.push("@no-redirect");
                }
                if req.directives.no_cookie_jar {
                    tags.push("@no-cookie-jar");
                }
                if req.directives.no_log {
                    tags.push("@no-log");
                }
                if !req.pre_scripts.is_empty() {
                    tags.push("pre-script");
                }
                if !req.response_handlers.is_empty() {
                    tags.push("handler");
                }
                let tag_str = if tags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", tags.join(", "))
                };
                println!(
                    "{:>2}. {:<20} {:<9} {} (line {}){}",
                    req.index,
                    req.name.bold(),
                    color_method(&req.method),
                    req.url,
                    req.line,
                    tag_str.dimmed()
                );
            }
            Ok(0)
        }
        Some(Commands::Validate {
            files,
            env,
            env_file,
            private_env_file,
        }) => {
            let mut has_issues = false;
            for path in &files {
                let parsed = parse_file(path)?;
                let dir = path.parent().unwrap_or_else(|| Path::new("."));
                let store =
                    EnvStore::load(dir, env_file.as_deref(), private_env_file.as_deref())?;
                let opts = ExecutionOptions {
                    env_name: env.clone(),
                    use_cookies: false,
                    save_history: false,
                    ..ExecutionOptions::default()
                };
                let session = ExecutionSession::new(opts, store);

                let mut unresolved_total = Vec::new();
                for req in parsed.requests() {
                    let ctx = session.build_variable_context(
                        &parsed,
                        req,
                        &IndexMap::new(),
                        &IndexMap::new(),
                    );
                    let mut missing = ctx.find_unresolved(&req.url);
                    for h in &req.headers {
                        missing.extend(ctx.find_unresolved(&h.value));
                    }
                    if let crate::model::RequestBody::Text(t) = &req.body {
                        missing.extend(ctx.find_unresolved(t));
                    }
                    // Allow `$auth.token("id")` / `$auth.idToken("id")` if defined in Security.Auth
                    missing.retain(|var| {
                        let wrapped = format!("{{{{{var}}}}}");
                        let auth_phs = crate::auth::find_auth_placeholders(&wrapped);
                        if let Some(ph) = auth_phs.first() {
                            session
                                .env_store
                                .auth_config(env.as_deref(), &ph.auth_id)
                                .is_none()
                        } else {
                            true
                        }
                    });
                    missing.sort();
                    missing.dedup();
                    if !missing.is_empty() {
                        unresolved_total.push((req.name.clone(), missing));
                    }
                }

                if unresolved_total.is_empty() {
                    println!(
                        "{} {} ({} requests valid)",
                        "OK".green().bold(),
                        path.display(),
                        parsed.requests().len()
                    );
                } else {
                    has_issues = true;
                    println!("{} {}", "WARN".yellow().bold(), path.display());
                    for (req_name, vars) in unresolved_total {
                        println!(
                            "  Request '{}': unresolved variables: {}",
                            req_name,
                            vars.join(", ").yellow()
                        );
                    }
                }
            }
            Ok(if has_issues { 1 } else { 0 })
        }
        Some(Commands::FromCurl { args }) => {
            let combined = if args.len() == 1 {
                args[0].clone()
            } else {
                shell_words::join(&args)
            };
            let http = curl_to_http(&combined)?;
            print!("{http}");
            Ok(0)
        }
        Some(Commands::ToCurl {
            file,
            name,
            index,
            env,
            env_file,
            private_env_file,
            show_secrets,
        }) => {
            let parsed = parse_file(&file)?;
            let dir = file.parent().unwrap_or_else(|| Path::new("."));
            let store = EnvStore::load(dir, env_file.as_deref(), private_env_file.as_deref())?;
            let opts = ExecutionOptions {
                env_name: env,
                use_cookies: false,
                save_history: false,
                ..ExecutionOptions::default()
            };
            let session = ExecutionSession::new(opts, store);

            let reqs = parsed.requests();
            let chosen = if let Some(n) = name {
                reqs.into_iter()
                    .find(|r| r.name.eq_ignore_ascii_case(&n))
                    .ok_or(JbHttpError::RequestNotFound(n))?
            } else {
                let target_idx = index.unwrap_or(1);
                reqs.into_iter()
                    .find(|r| r.index == target_idx)
                    .ok_or_else(|| JbHttpError::RequestNotFound(format!("#{target_idx}")))?
            };

            let resolved =
                session.resolve_request(&parsed, chosen, &IndexMap::new(), &IndexMap::new());
            let final_req = if show_secrets {
                resolved
            } else {
                let secrets = session.all_secrets();
                let redacted = crate::redact::redact_resolved_request(&resolved, &secrets);
                if redacted.url != resolved.url
                    || redacted
                        .headers
                        .iter()
                        .zip(&resolved.headers)
                        .any(|(a, b)| a.value != b.value)
                {
                    eprintln!(
                        "{}",
                        "Note: private env secrets redacted (pass --show-secrets to include them)."
                            .dimmed()
                    );
                }
                redacted
            };
            println!("{}", request_to_curl(&final_req));
            Ok(0)
        }
    }
}

fn parse_cli_vars(raw: &[String]) -> Result<IndexMap<String, String>> {
    let mut map = IndexMap::new();
    for item in raw {
        let (k, v) = item.split_once('=').ok_or_else(|| {
            JbHttpError::Variable(format!(
                "Invalid --var '{item}': expected KEY=VALUE format"
            ))
        })?;
        map.insert(k.trim().to_string(), v.to_string());
    }
    Ok(map)
}

fn color_method(method: &str) -> colored::ColoredString {
    match method {
        "GET" => method.green().bold(),
        "POST" => method.yellow().bold(),
        "PUT" => method.blue().bold(),
        "PATCH" => method.cyan().bold(),
        "DELETE" => method.red().bold(),
        "GRAPHQL" => method.magenta().bold(),
        "WEBSOCKET" => method.bright_cyan().bold(),
        _ => method.white().bold(),
    }
}

fn print_outcome(o: &ExecutionOutcome, level: LogLevel) {
    println!(
        "{} {} {}",
        format!("[{}]", o.request_name).cyan().bold(),
        color_method(&o.resolved.method),
        o.resolved.url
    );

    if matches!(level, LogLevel::Verbose) {
        for h in &o.resolved.headers {
            println!("  > {}: {}", h.name.dimmed(), h.value);
        }
    }

    if let Some(err) = &o.error {
        println!("  {} {}", "ERROR:".red().bold(), err);
    } else if let Some(resp) = &o.response {
        let status_str = format!("{} {}", resp.status, resp.status_text);
        let colored_status = match resp.status {
            200..=299 => status_str.green().bold(),
            300..=399 => status_str.yellow().bold(),
            _ => status_str.red().bold(),
        };
        println!(
            "  {} {} ({} ms, {} B)",
            resp.version.dimmed(),
            colored_status,
            resp.duration_ms,
            resp.body_bytes.len()
        );

        if matches!(level, LogLevel::Headers | LogLevel::Verbose) {
            for h in &resp.headers {
                println!("  < {}: {}", h.name.cyan(), h.value);
            }
        }

        if matches!(level, LogLevel::Verbose) && !resp.body.is_empty() {
            println!();
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&resp.body) {
                if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                    println!("{pretty}");
                } else {
                    println!("{}", resp.body);
                }
            } else {
                println!("{}", resp.body);
            }
        }
    } else {
        println!("  {}", "(dry-run)".dimmed());
    }

    if let Some(saved) = &o.saved_output_path {
        println!("  {} {}", "Saved response →".yellow(), saved.display());
    }

    for log in &o.logs {
        println!("  {} {}", "[log]".dimmed(), log);
    }

    for t in &o.tests {
        if t.passed {
            println!("  {} {}", "✓".green().bold(), t.name);
        } else {
            println!(
                "  {} {} — {}",
                "✗".red().bold(),
                t.name,
                t.error.as_deref().unwrap_or("failed").red()
            );
        }
    }

    println!();
}

fn print_summary(outcomes: &[ExecutionOutcome]) {
    let total_reqs = outcomes.len();
    let failed_reqs = outcomes.iter().filter(|o| o.error.is_some()).count();
    let total_tests: usize = outcomes.iter().map(|o| o.tests.len()).sum();
    let passed_tests: usize = outcomes
        .iter()
        .flat_map(|o| o.tests.iter())
        .filter(|t| t.passed)
        .count();

    println!(
        "Summary: {} requests ({} errors), {}/{} tests passed",
        total_reqs, failed_reqs, passed_tests, total_tests
    );
}

fn render_junit_xml(outcomes: &[ExecutionOutcome]) -> String {
    let total_cases: usize = outcomes
        .iter()
        .map(|o| o.tests.len().max(1))
        .sum();
    let failures: usize = outcomes
        .iter()
        .map(|o| {
            if o.error.is_some() {
                1
            } else {
                o.tests.iter().filter(|t| !t.passed).count()
            }
        })
        .sum();

    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuite name=\"jbhttp\" tests=\"{total_cases}\" failures=\"{failures}\">\n"
    );

    for o in outcomes {
        let time_s = o
            .response
            .as_ref()
            .map(|r| r.duration_ms as f64 / 1000.0)
            .unwrap_or(0.0);
        if o.tests.is_empty() {
            xml.push_str(&format!(
                "  <testcase classname=\"jbhttp\" name=\"{}\" time=\"{time_s:.3}\"",
                xml_escape(&o.request_name)
            ));
            if let Some(err) = &o.error {
                xml.push_str(&format!(
                    ">\n    <failure message=\"{}\"/>\n  </testcase>\n",
                    xml_escape(err)
                ));
            } else {
                xml.push_str("/>\n");
            }
        } else {
            for t in &o.tests {
                xml.push_str(&format!(
                    "  <testcase classname=\"{}\" name=\"{}\" time=\"{time_s:.3}\"",
                    xml_escape(&o.request_name),
                    xml_escape(&t.name)
                ));
                if t.passed {
                    xml.push_str("/>\n");
                } else {
                    xml.push_str(&format!(
                        ">\n    <failure message=\"{}\"/>\n  </testcase>\n",
                        xml_escape(t.error.as_deref().unwrap_or("Assertion failed"))
                    ));
                }
            }
        }
    }

    xml.push_str("</testsuite>");
    xml
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
