use crate::error::{JbHttpError, Result};
use crate::model::{Header, HttpResponse, RequestBody, ResolvedRequest, ScriptSource, TestResult};
use base64::Engine;
use boa_engine::{js_string, Context, JsArgs, JsError, JsResult, JsValue, NativeFunction, Source};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json_path::JsonPath;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct ScriptOutput {
    pub global_vars: IndexMap<String, String>,
    pub request_vars: IndexMap<String, String>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub aborted: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct JsBridgeState {
    global: IndexMap<String, Value>,
    request_vars: IndexMap<String, String>,
    env: IndexMap<String, String>,
    request: JsRequestSnapshot,
    response: Option<JsResponseSnapshot>,
    tests: Vec<TestResult>,
    logs: Vec<String>,
    aborted: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct JsRequestSnapshot {
    method: String,
    url_raw: String,
    url_substituted: String,
    headers: Vec<Header>,
    body_raw: String,
    body_substituted: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct JsResponseSnapshot {
    status: u16,
    status_text: String,
    headers: Vec<Header>,
    body_raw: String,
    content_type: Option<String>,
    charset: Option<String>,
    ws_messages: Vec<crate::model::WsTranscriptEntry>,
}

const JS_PRELUDE: &str = r#"
const __JB_EXIT_SENTINEL = "__JB_CLIENT_EXIT__";

function __jbFormatLog(args) {
    return args.map(a => {
        if (typeof a === "string") return a;
        if (a === undefined) return "undefined";
        if (a === null) return "null";
        try { return JSON.stringify(a); } catch (_) { return String(a); }
    }).join(" ");
}

const client = {
    global: {
        set(name, value) {
            __jb_state.global[String(name)] = value === undefined ? null : value;
        },
        get(name) {
            const k = String(name);
            return Object.prototype.hasOwnProperty.call(__jb_state.global, k)
                ? __jb_state.global[k]
                : null;
        },
        isEmpty() {
            return Object.keys(__jb_state.global).length === 0;
        },
        clear(name) {
            delete __jb_state.global[String(name)];
        },
        clearAll() {
            __jb_state.global = {};
        }
    },
    test(testName, func) {
        try {
            func();
            __jb_state.tests.push({ name: String(testName), passed: true, error: null });
        } catch (err) {
            if (err && err.message === __JB_EXIT_SENTINEL) {
                throw err;
            }
            const msg = (err && err.message) ? String(err.message) : String(err);
            __jb_state.tests.push({ name: String(testName), passed: false, error: msg });
        }
    },
    assert(condition, message) {
        if (!condition) {
            throw new Error(message !== undefined ? String(message) : "Assertion failed");
        }
    },
    log(...args) {
        __jb_state.logs.push(__jbFormatLog(args));
    },
    exit() {
        __jb_state.aborted = true;
        throw new Error(__JB_EXIT_SENTINEL);
    }
};

const console = {
    log(...args) { client.log(...args); },
    info(...args) { client.log(...args); },
    warn(...args) { client.log("[WARN]", ...args); },
    error(...args) { client.log("[ERROR]", ...args); }
};

const request = {
    method: __jb_state.request.method,
    url: {
        getRaw() { return __jb_state.request.url_raw; },
        tryGetSubstituted() { return __jb_state.request.url_substituted; },
        toString() { return __jb_state.request.url_substituted; }
    },
    headers: {
        findByName(name) {
            const lower = String(name).toLowerCase();
            const found = __jb_state.request.headers.find(h => h.name.toLowerCase() === lower);
            return found ? { name: found.name, getRawValue: () => found.value, tryGetSubstitutedValue: () => found.value } : null;
        },
        all() {
            return __jb_state.request.headers.map(h => ({
                name: h.name,
                getRawValue: () => h.value,
                tryGetSubstitutedValue: () => h.value
            }));
        }
    },
    body: {
        getRaw() { return __jb_state.request.body_raw; },
        tryGetSubstituted() { return __jb_state.request.body_substituted; }
    },
    variables: {
        set(name, value) {
            __jb_state.request_vars[String(name)] = value === undefined || value === null ? "" : String(value);
        },
        get(name) {
            const k = String(name);
            return Object.prototype.hasOwnProperty.call(__jb_state.request_vars, k)
                ? __jb_state.request_vars[k]
                : null;
        }
    },
    environment: {
        get(name) {
            const k = String(name);
            return Object.prototype.hasOwnProperty.call(__jb_state.env, k)
                ? __jb_state.env[k]
                : null;
        }
    }
};

let response = null;
if (__jb_state.response) {
    const r = __jb_state.response;
    let parsedBody = r.body_raw;
    const ctLower = (r.content_type || "").toLowerCase();
    const looksJson = ctLower.includes("json")
        || r.body_raw.trim().startsWith("{")
        || r.body_raw.trim().startsWith("[");
    if (looksJson && r.body_raw.trim().length > 0) {
        try {
            parsedBody = JSON.parse(r.body_raw);
        } catch (_) {
            parsedBody = r.body_raw;
        }
    }

    response = {
        status: r.status,
        statusText: r.status_text,
        body: parsedBody,
        rawBody: r.body_raw,
        contentType: {
            mimeType: r.content_type || "",
            charset: r.charset || "utf-8"
        },
        headers: {
            valueOf(name) {
                const lower = String(name).toLowerCase();
                const found = r.headers.find(h => h.name.toLowerCase() === lower);
                return found ? found.value : null;
            },
            valuesOf(name) {
                const lower = String(name).toLowerCase();
                return r.headers.filter(h => h.name.toLowerCase() === lower).map(h => h.value);
            }
        },
        wsMessages: r.ws_messages || []
    };
}

function jsonPath(obj, expr) {
    const jsonStr = (typeof obj === "string") ? obj : JSON.stringify(obj);
    const resultJson = __jb_native_json_path(jsonStr, String(expr));
    return JSON.parse(resultJson);
}

function btoa(str) {
    return __jb_native_btoa(String(str));
}

function atob(str) {
    return __jb_native_atob(String(str));
}

function sleep(ms) {
    __jb_native_sleep(Number(ms) || 0);
    return Promise.resolve();
}
"#;

/// Load script text from an inline block or an external file relative to `base_dir`.
pub fn load_script_source(src: &ScriptSource, base_dir: &Path) -> Result<String> {
    match src {
        ScriptSource::Inline(code) => Ok(code.clone()),
        ScriptSource::File(rel) => {
            let path = if Path::new(rel).is_absolute() {
                Path::new(rel).to_path_buf()
            } else {
                base_dir.join(rel)
            };
            std::fs::read_to_string(&path).map_err(|source| JbHttpError::Io { path, source })
        }
    }
}

/// Execute one or more JetBrains HTTP Client scripts (pre-request or response handler).
#[allow(clippy::too_many_arguments)]
pub fn run_scripts(
    phase: &str,
    prelude_scripts: &[String],
    scripts: &[ScriptSource],
    base_dir: &Path,
    global_vars: &IndexMap<String, String>,
    request_vars: &IndexMap<String, String>,
    env_vars: &IndexMap<String, String>,
    raw_url: &str,
    raw_body: &str,
    resolved: &ResolvedRequest,
    response: Option<&HttpResponse>,
) -> Result<ScriptOutput> {
    if scripts.is_empty() {
        return Ok(ScriptOutput {
            global_vars: global_vars.clone(),
            request_vars: request_vars.clone(),
            ..Default::default()
        });
    }

    let mut loaded_scripts = Vec::with_capacity(scripts.len());
    for s in scripts {
        loaded_scripts.push(load_script_source(s, base_dir)?);
    }

    let global_json: IndexMap<String, Value> = global_vars
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();

    let body_substituted = match &resolved.body {
        RequestBody::Text(t) => t.clone(),
        RequestBody::GraphQl { query, .. } => query.clone(),
        _ => String::new(),
    };

    let state = JsBridgeState {
        global: global_json,
        request_vars: request_vars.clone(),
        env: env_vars.clone(),
        request: JsRequestSnapshot {
            method: resolved.method.clone(),
            url_raw: raw_url.to_string(),
            url_substituted: resolved.url.clone(),
            headers: resolved.headers.clone(),
            body_raw: raw_body.to_string(),
            body_substituted,
        },
        response: response.map(|r| JsResponseSnapshot {
            status: r.status,
            status_text: r.status_text.clone(),
            headers: r.headers.clone(),
            body_raw: r.body.clone(),
            content_type: r.content_type.clone(),
            charset: r.charset.clone(),
            ws_messages: r.ws_messages.clone(),
        }),
        tests: Vec::new(),
        logs: Vec::new(),
        aborted: false,
    };

    let state_json = serde_json::to_string(&state)?;

    let mut context = Context::default();
    register_native_helpers(&mut context).map_err(|e| JbHttpError::Script {
        phase: phase.to_string(),
        message: format!("Failed to register host functions: {e}"),
    })?;

    // Inject state JSON and JetBrains API prelude
    let init_code = format!(
        "var __jb_state = JSON.parse({});\n{}",
        serde_json::to_string(&state_json)?,
        JS_PRELUDE
    );
    context
        .eval(Source::from_bytes(init_code.as_bytes()))
        .map_err(|e| JbHttpError::Script {
            phase: phase.to_string(),
            message: format!("Failed to initialize JS runtime: {e}"),
        })?;

    // Run file-wide ={% ... %} prelude scripts first
    for prelude in prelude_scripts {
        eval_user_script(&mut context, phase, prelude)?;
    }

    // Run each script in sequence
    for code in &loaded_scripts {
        let aborted = eval_user_script(&mut context, phase, code)?;
        if aborted {
            break;
        }
    }

    // Extract updated state back to Rust
    let out_val = context
        .eval(Source::from_bytes("JSON.stringify(__jb_state)".as_bytes()))
        .map_err(|e| JbHttpError::Script {
            phase: phase.to_string(),
            message: format!("Failed to serialize script state: {e}"),
        })?;

    let out_str = out_val
        .to_string(&mut context)
        .map_err(|e| JbHttpError::Script {
            phase: phase.to_string(),
            message: format!("Failed to convert state to string: {e}"),
        })?
        .to_std_string_escaped();

    let updated: JsBridgeState = serde_json::from_str(&out_str)?;

    let mut next_global = IndexMap::new();
    for (k, v) in updated.global {
        let s = match v {
            Value::String(s) => s,
            Value::Null => String::new(),
            other => other.to_string(),
        };
        next_global.insert(k, s);
    }

    Ok(ScriptOutput {
        global_vars: next_global,
        request_vars: updated.request_vars,
        tests: updated.tests,
        logs: updated.logs,
        aborted: updated.aborted,
    })
}

fn eval_user_script(context: &mut Context, phase: &str, code: &str) -> Result<bool> {
    // Wrap in try/catch to gracefully catch client.exit() sentinel
    let wrapped = if contains_top_level_await(code) {
        format!(
            "(async () => {{\n{code}\n}})().catch(e => {{ if (!e || e.message !== __JB_EXIT_SENTINEL) {{ __jb_async_err = e; }} }});"
        )
    } else {
        format!(
            "try {{\n{code}\n}} catch (e) {{ if (!e || e.message !== __JB_EXIT_SENTINEL) {{ throw e; }} }}"
        )
    };

    context
        .eval(Source::from_bytes("var __jb_async_err = null;".as_bytes()))
        .map_err(|e| JbHttpError::Script {
            phase: phase.to_string(),
            message: e.to_string(),
        })?;

    context
        .eval(Source::from_bytes(wrapped.as_bytes()))
        .map_err(|e| JbHttpError::Script {
            phase: phase.to_string(),
            message: e.to_string(),
        })?;

    context.run_jobs();

    let async_err = context
        .eval(Source::from_bytes(
            "__jb_async_err ? (__jb_async_err.message || String(__jb_async_err)) : ''".as_bytes(),
        ))
        .map_err(|e| JbHttpError::Script {
            phase: phase.to_string(),
            message: e.to_string(),
        })?;
    let err_str = async_err
        .to_string(context)
        .map(|s| s.to_std_string_escaped())
        .unwrap_or_default();
    if !err_str.is_empty() {
        return Err(JbHttpError::Script {
            phase: phase.to_string(),
            message: err_str,
        });
    }

    let aborted = context
        .eval(Source::from_bytes("__jb_state.aborted".as_bytes()))
        .map(|v| v.to_boolean())
        .unwrap_or(false);

    Ok(aborted)
}

fn contains_top_level_await(code: &str) -> bool {
    code.contains("await ") || code.contains("await(")
}

fn register_native_helpers(context: &mut Context) -> JsResult<()> {
    context.register_global_builtin_callable(
        js_string!("__jb_native_json_path"),
        2,
        NativeFunction::from_fn_ptr(native_json_path),
    )?;
    context.register_global_builtin_callable(
        js_string!("__jb_native_btoa"),
        1,
        NativeFunction::from_fn_ptr(native_btoa),
    )?;
    context.register_global_builtin_callable(
        js_string!("__jb_native_atob"),
        1,
        NativeFunction::from_fn_ptr(native_atob),
    )?;
    context.register_global_builtin_callable(
        js_string!("__jb_native_sleep"),
        1,
        NativeFunction::from_fn_ptr(native_sleep),
    )?;
    Ok(())
}

fn native_json_path(
    _this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    let json_str = args
        .get_or_undefined(0)
        .to_string(context)?
        .to_std_string_escaped();
    let expr = args
        .get_or_undefined(1)
        .to_string(context)?
        .to_std_string_escaped();

    let value: Value = serde_json::from_str(&json_str)
        .map_err(|e| JsError::from_opaque(js_string!(format!("jsonPath invalid JSON: {e}")).into()))?;

    let path = JsonPath::parse(&expr)
        .map_err(|e| JsError::from_opaque(js_string!(format!("Invalid JSONPath '{expr}': {e}")).into()))?;

    let nodes = path.query(&value);
    let is_indefinite = expr.contains("..") || expr.contains('*') || expr.contains("?(") || expr.contains(':');

    let result_val = if is_indefinite {
        Value::Array(nodes.all().into_iter().cloned().collect())
    } else {
        match nodes.all().as_slice() {
            [] => Value::Null,
            [single] => (*single).clone(),
            many => Value::Array(many.iter().map(|v| (*v).clone()).collect()),
        }
    };

    let serialized = serde_json::to_string(&result_val).unwrap_or_else(|_| "null".to_string());
    Ok(JsValue::from(js_string!(serialized)))
}

fn native_btoa(_this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let input = args
        .get_or_undefined(0)
        .to_string(context)?
        .to_std_string_escaped();
    let encoded = base64::engine::general_purpose::STANDARD.encode(input.as_bytes());
    Ok(JsValue::from(js_string!(encoded)))
}

fn native_atob(_this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let input = args
        .get_or_undefined(0)
        .to_string(context)?
        .to_std_string_escaped();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(input.as_bytes())
        .map_err(|e| JsError::from_opaque(js_string!(format!("atob invalid base64: {e}")).into()))?;
    let s = String::from_utf8_lossy(&decoded).into_owned();
    Ok(JsValue::from(js_string!(s)))
}

fn native_sleep(_this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let ms = args.get_or_undefined(0).to_number(context).unwrap_or(0.0);
    let clamped = (ms.max(0.0) as u64).min(30_000);
    if clamped > 0 {
        std::thread::sleep(Duration::from_millis(clamped));
    }
    Ok(JsValue::undefined())
}
