pub mod commands;
pub mod state;

use state::ManagedState;
use std::path::PathBuf;

fn detect_initial_workspace() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    // When running `pnpm tauri dev` inside `desktop/`, look at parent repo `examples/` first
    let candidates = [
        cwd.join("examples"),
        cwd.parent().map(|p| p.join("examples")).unwrap_or_default(),
        cwd.parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("examples"))
            .unwrap_or_default(),
        cwd.clone(),
    ];
    for c in candidates {
        if c.is_dir() && !jbhttp::workspace::discover_http_files(&c).is_empty() {
            return c;
        }
    }
    cwd
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_workspace = detect_initial_workspace();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ManagedState::new(initial_workspace))
        .invoke_handler(tauri::generate_handler![
            commands::open_workspace,
            commands::read_file,
            commands::write_file,
            commands::create_http_file,
            commands::parse_http_content,
            commands::set_environment,
            commands::get_session_inspector,
            commands::preview_resolved,
            commands::run_request,
            commands::run_all_requests,
            commands::convert_curl,
            commands::clear_globals,
            commands::clear_cookies,
        ])
        .run(tauri::generate_context!())
        .expect("error while running jbhttp desktop application");
}
