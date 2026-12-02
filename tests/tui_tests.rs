use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use indexmap::IndexMap;
use jbhttp::model::{ExecutionOutcome, Header, HttpResponse, Protocol, RequestBody, ResolvedRequest, TestResult};
use jbhttp::tui::app::{AppAction, AppState, FocusPane, ModalState, RequestViewMode, ResponseTab};
use jbhttp::tui::ui;
use jbhttp::{parse_str, EnvStore};
use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn tui_renders_and_handles_navigation_tabs_and_modals() {
    let src = r#"
### Get Users
# @name get-users
GET {{host}}/users
Accept: application/json
X-Api-Key: {{apiKey}}

### Create User
# @name create-user
POST {{host}}/users
Content-Type: application/json

{"name": "Ada"}
"#;
    let file = parse_str(src).unwrap();
    let mut env_store = EnvStore::default();
    let mut dev_vars = IndexMap::new();
    dev_vars.insert("host".to_string(), "https://api.example.com".to_string());
    env_store.public_envs.insert("dev".to_string(), dev_vars);
    let mut priv_vars = IndexMap::new();
    priv_vars.insert("apiKey".to_string(), "super-secret-value".to_string());
    env_store.private_envs.insert("dev".to_string(), priv_vars);

    let mut app = AppState::from_in_memory(file, env_store, Some("dev".to_string()));

    // Attach a mock outcome to request #1 so response pane renders all tabs
    app.apply_outcome(ExecutionOutcome {
        request_name: "get-users".to_string(),
        request_index: 1,
        resolved: ResolvedRequest {
            protocol: Protocol::Http,
            method: "GET".to_string(),
            url: "https://api.example.com/users".to_string(),
            http_version: None,
            headers: vec![],
            body: RequestBody::Empty,
        },
        response: Some(HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            version: "HTTP/1.1".to_string(),
            headers: vec![Header {
                name: "content-type".to_string(),
                value: "application/json".to_string(),
            }],
            body: r#"{"users":["Ada","Grace"]}"#.to_string(),
            body_bytes: br#"{"users":["Ada","Grace"]}"#.to_vec(),
            content_type: Some("application/json".to_string()),
            charset: Some("utf-8".to_string()),
            duration_ms: 25,
            ws_messages: vec![],
        }),
        tests: vec![TestResult {
            name: "Status is 200".to_string(),
            passed: true,
            error: None,
        }],
        logs: vec!["fetched 2 users".to_string()],
        saved_output_path: None,
        error: None,
    });

    let backend = TestBackend::new(120, 36);
    let mut terminal = Terminal::new(backend).unwrap();

    // 1. Initial render
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let rendered = buffer_to_string(terminal.backend().buffer());
    assert!(rendered.contains("jbhttp"));
    assert!(rendered.contains("get-users"));
    assert!(rendered.contains("create-user"));
    assert!(rendered.contains("200 OK"));
    assert!(rendered.contains("Ada"));

    // 2. Toggle Resolved preview ('v') — secrets remain redacted until 's' is pressed
    app.handle_key_event(key(KeyCode::Char('v')));
    assert_eq!(app.request_view_mode, RequestViewMode::Resolved);
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let resolved_view = buffer_to_string(terminal.backend().buffer());
    assert!(resolved_view.contains("https://api.example.com/users"));
    assert!(resolved_view.contains("***REDACTED***"));
    assert!(!resolved_view.contains("super-secret-value"));

    // 3. Cycle response tabs 2 (Headers), 3 (Tests), 4 (Variables), 5 (Cookies)
    app.handle_key_event(key(KeyCode::Char('2')));
    assert_eq!(app.response_tab, ResponseTab::Headers);
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    assert!(buffer_to_string(terminal.backend().buffer()).contains("content-type"));

    app.handle_key_event(key(KeyCode::Char('3')));
    assert_eq!(app.response_tab, ResponseTab::TestsAndLogs);
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let tests_view = buffer_to_string(terminal.backend().buffer());
    assert!(tests_view.contains("Status is 200"));
    assert!(tests_view.contains("fetched 2 users"));

    app.handle_key_event(key(KeyCode::Char('4')));
    assert_eq!(app.response_tab, ResponseTab::Variables);
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let vars_masked = buffer_to_string(terminal.backend().buffer());
    assert!(vars_masked.contains("https://api.example.com"));
    assert!(vars_masked.contains("••••••••"));
    assert!(!vars_masked.contains("super-secret-value"));

    // Toggle secret reveal ('s')
    app.handle_key_event(key(KeyCode::Char('s')));
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let vars_revealed = buffer_to_string(terminal.backend().buffer());
    assert!(vars_revealed.contains("super-secret-value"));

    // 4. Open and close cURL modal ('c', Esc)
    app.handle_key_event(key(KeyCode::Char('c')));
    assert!(matches!(app.modal, ModalState::CurlPreview { .. }));
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    assert!(buffer_to_string(terminal.backend().buffer()).contains("curl"));
    app.handle_key_event(key(KeyCode::Esc));
    assert_eq!(app.modal, ModalState::None);

    // 5. Open EnvPicker ('e') and switch to None
    app.handle_key_event(key(KeyCode::Char('e')));
    assert!(matches!(app.modal, ModalState::EnvPicker { .. }));
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    app.handle_key_event(key(KeyCode::Up));
    app.handle_key_event(key(KeyCode::Enter));
    assert_eq!(app.modal, ModalState::None);
    assert_eq!(app.session.options.env_name, None);

    // 6. Navigate requests list ('j'), trigger run ('Enter'), cycle focus ('Tab'), quit ('q')
    app.handle_key_event(key(KeyCode::Char('j')));
    assert_eq!(app.selected_request, 1);
    assert_eq!(app.handle_key_event(key(KeyCode::Enter)), AppAction::RunSelected);

    app.handle_key_event(key(KeyCode::Tab));
    assert_eq!(app.focus, FocusPane::RequestView);

    app.handle_key_event(key(KeyCode::Char('?')));
    assert_eq!(app.modal, ModalState::Help);
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    assert!(buffer_to_string(terminal.backend().buffer()).contains("Keyboard Shortcuts"));
    app.handle_key_event(key(KeyCode::Esc));

    assert_eq!(app.handle_key_event(key(KeyCode::Char('q'))), AppAction::Quit);
}

fn buffer_to_string(buf: &ratatui::buffer::Buffer) -> String {
    let mut s = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            s.push_str(buf[(x, y)].symbol());
        }
        s.push('\n');
    }
    s
}
