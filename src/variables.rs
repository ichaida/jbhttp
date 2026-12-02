use chrono::Utc;
use indexmap::IndexMap;
use rand::Rng;
use regex::Regex;
use std::path::PathBuf;
use std::sync::OnceLock;
use uuid::Uuid;

/// Layered variable context following JetBrains HTTP Client precedence.
#[derive(Debug, Clone, Default)]
pub struct VariableContext {
    /// Highest precedence: `run #Req (@k=v)` overrides.
    pub run_overrides: IndexMap<String, String>,
    /// Per-request variables set via `request.variables.set(k, v)`.
    pub request_vars: IndexMap<String, String>,
    /// Session-scoped variables set via `client.global.set(k, v)`.
    pub global_vars: IndexMap<String, String>,
    /// CLI overrides (`--var k=v`).
    pub cli_vars: IndexMap<String, String>,
    /// Variables declared inside the current request section (`@k = v`).
    pub local_vars: IndexMap<String, String>,
    /// File-level variables (`@k = v`).
    pub file_vars: IndexMap<String, String>,
    /// Variables from `http-client.private.env.json`.
    pub private_env: IndexMap<String, String>,
    /// Variables from `http-client.env.json`.
    pub public_env: IndexMap<String, String>,
    /// Workspace root path for `{{$projectRoot}}`.
    pub project_root: PathBuf,
}

impl VariableContext {
    pub fn new(project_root: PathBuf) -> Self {
        Self {
            project_root,
            ..Default::default()
        }
    }

    /// Resolve a single variable name (without `{{` / `}}`) according to JetBrains precedence.
    pub fn get(&self, name: &str) -> Option<String> {
        let key = name.trim();

        // Check layered static/runtime scopes first
        let layers = [
            &self.run_overrides,
            &self.request_vars,
            &self.global_vars,
            &self.cli_vars,
            &self.local_vars,
            &self.file_vars,
            &self.private_env,
            &self.public_env,
        ];

        for layer in layers {
            if let Some(val) = layer.get(key) {
                return Some(val.clone());
            }
        }

        // Dynamic variables starting with `$`
        if key.starts_with('$') {
            return self.resolve_dynamic(key);
        }

        None
    }

    /// Return a flattened snapshot of all static/session variables (effective value + source layer).
    pub fn snapshot(&self) -> Vec<(String, String, &'static str)> {
        let mut seen: IndexMap<String, (String, &'static str)> = IndexMap::new();
        let layers: [(&IndexMap<String, String>, &'static str); 8] = [
            (&self.public_env, "env"),
            (&self.private_env, "private-env"),
            (&self.file_vars, "file"),
            (&self.local_vars, "local"),
            (&self.cli_vars, "cli"),
            (&self.global_vars, "client.global"),
            (&self.request_vars, "request.variables"),
            (&self.run_overrides, "run-override"),
        ];

        for (map, source) in layers {
            for (k, v) in map {
                seen.insert(k.clone(), (v.clone(), source));
            }
        }

        seen.into_iter()
            .map(|(k, (v, src))| (k, v, src))
            .collect()
    }

    /// Interpolate all `{{variable}}` expressions in `input`, up to 8 nested passes.
    pub fn interpolate(&self, input: &str) -> String {
        if !input.contains("{{") {
            return input.to_string();
        }

        let re = var_regex();
        let mut current = input.to_string();

        for _ in 0..8 {
            let mut changed = false;
            let next = re
                .replace_all(&current, |caps: &regex::Captures| {
                    let expr = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                    if let Some(val) = self.get(expr) {
                        changed = true;
                        val
                    } else {
                        caps.get(0).map(|m| m.as_str()).unwrap_or("").to_string()
                    }
                })
                .into_owned();

            current = next;
            if !changed || !current.contains("{{") {
                break;
            }
        }

        current
    }

    /// Return any `{{variable}}` names that cannot be resolved in the current context.
    pub fn find_unresolved(&self, input: &str) -> Vec<String> {
        let re = var_regex();
        let mut missing = Vec::new();
        for caps in re.captures_iter(input) {
            if let Some(m) = caps.get(1) {
                let expr = m.as_str().trim();
                if self.get(expr).is_none() && !missing.iter().any(|x| x == expr) {
                    missing.push(expr.to_string());
                }
            }
        }
        missing
    }

    fn resolve_dynamic(&self, key: &str) -> Option<String> {
        let mut rng = rand::rng();

        match key {
            "$uuid" | "$random.uuid" => return Some(Uuid::new_v4().to_string()),
            "$timestamp" => return Some(Utc::now().timestamp().to_string()),
            "$isoTimestamp" => return Some(Utc::now().to_rfc3339()),
            "$randomInt" => return Some(rng.random_range(0..=1000).to_string()),
            "$random.integer" => return Some(rng.random_range(0..=1000).to_string()),
            "$random.float" => return Some(format!("{:.4}", rng.random_range(0.0..1000.0f64))),
            "$random.email" => {
                let user = random_alphanumeric(&mut rng, 8).to_ascii_lowercase();
                return Some(format!("{user}@example.com"));
            }
            "$projectRoot" => return Some(self.project_root.to_string_lossy().into_owned()),
            "$historyFolder" => {
                return Some(
                    self.project_root
                        .join(".idea")
                        .join("httpRequests")
                        .to_string_lossy()
                        .into_owned(),
                );
            }
            _ => {}
        }

        // $env.VAR_NAME or $processEnv VAR_NAME
        if let Some(env_var) = key.strip_prefix("$env.") {
            return std::env::var(env_var.trim()).ok();
        }
        if let Some(env_var) = key.strip_prefix("$processEnv ") {
            return std::env::var(env_var.trim()).ok();
        }

        // Parameterized $random.* functions
        if let Some(args) = extract_fn_args(key, "$random.integer") {
            let (min, max) = parse_i64_range(args).unwrap_or((0, 1000));
            let lo = min.min(max);
            let hi = min.max(max);
            return Some(rng.random_range(lo..=hi).to_string());
        }
        if let Some(args) = extract_fn_args(key, "$random.float") {
            let (min, max) = parse_f64_range(args).unwrap_or((0.0, 1000.0));
            let lo = min.min(max);
            let hi = min.max(max);
            return Some(format!("{:.4}", rng.random_range(lo..=hi)));
        }
        if let Some(args) = extract_fn_args(key, "$random.alphabetic") {
            let len = args.trim().parse::<usize>().unwrap_or(10).min(1024);
            return Some(random_alphabetic(&mut rng, len));
        }
        if let Some(args) = extract_fn_args(key, "$random.alphanumeric") {
            let len = args.trim().parse::<usize>().unwrap_or(10).min(1024);
            return Some(random_alphanumeric(&mut rng, len));
        }
        if let Some(args) = extract_fn_args(key, "$random.hexadecimal") {
            let len = args.trim().parse::<usize>().unwrap_or(16).min(1024);
            return Some(random_hex(&mut rng, len));
        }

        None
    }
}

fn var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{\{\s*([^{}]+?)\s*\}\}").expect("valid regex"))
}

fn extract_fn_args<'a>(key: &'a str, fn_name: &str) -> Option<&'a str> {
    let rest = key.strip_prefix(fn_name)?.trim();
    rest.strip_prefix('(')?.strip_suffix(')')
}

fn parse_i64_range(args: &str) -> Option<(i64, i64)> {
    let mut parts = args.split(',').map(|s| s.trim().parse::<i64>().ok());
    match (parts.next()?, parts.next()) {
        (Some(a), Some(Some(b))) => Some((a, b)),
        (Some(max), None) => Some((0, max)),
        _ => None,
    }
}

fn parse_f64_range(args: &str) -> Option<(f64, f64)> {
    let mut parts = args.split(',').map(|s| s.trim().parse::<f64>().ok());
    match (parts.next()?, parts.next()) {
        (Some(a), Some(Some(b))) => Some((a, b)),
        (Some(max), None) => Some((0.0, max)),
        _ => None,
    }
}

fn random_alphabetic(rng: &mut impl Rng, len: usize) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    (0..len)
        .map(|_| CHARS[rng.random_range(0..CHARS.len())] as char)
        .collect()
}

fn random_alphanumeric(rng: &mut impl Rng, len: usize) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    (0..len)
        .map(|_| CHARS[rng.random_range(0..CHARS.len())] as char)
        .collect()
}

fn random_hex(rng: &mut impl Rng, len: usize) -> String {
    const CHARS: &[u8] = b"0123456789abcdef";
    (0..len)
        .map(|_| CHARS[rng.random_range(0..CHARS.len())] as char)
        .collect()
}
