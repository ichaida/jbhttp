pub mod app;
pub mod highlight;
pub mod ui;

use crate::error::{JbHttpError, Result};
use crate::executor::ExecutionSession;
use crate::model::ExecutionOutcome;
use crate::tui::app::{AppAction, AppState};
use crossterm::event::{Event, EventStream};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use futures_util::StreamExt;
use indexmap::IndexMap;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tokio::sync::mpsc;

enum BgEvent {
    Outcome(Box<ExecutionOutcome>),
    Finished {
        global_vars: IndexMap<String, String>,
        cookies: crate::cookies::CookieJar,
        auth_manager: crate::auth::AuthTokenManager,
        error: Option<String>,
    },
}

/// Launch the interactive Ratatui TUI.
pub async fn run_tui(
    target: Option<PathBuf>,
    env_name: Option<String>,
    env_file: Option<&Path>,
    private_env_file: Option<&Path>,
    insecure: bool,
) -> Result<()> {
    let mut app = AppState::load(target, env_name, env_file, private_env_file, insecure)?;

    // Install panic hook to restore terminal state on unexpected panics
    let orig_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        orig_hook(info);
    }));

    enable_raw_mode().map_err(|source| JbHttpError::Io {
        path: PathBuf::from("stdout"),
        source,
    })?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).map_err(|source| JbHttpError::Io {
        path: PathBuf::from("stdout"),
        source,
    })?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|source| JbHttpError::Io {
        path: PathBuf::from("stdout"),
        source,
    })?;

    let loop_res = run_event_loop(&mut terminal, &mut app).await;

    // Always restore terminal cleanly
    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    loop_res
}

async fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
) -> Result<()> {
    let mut events = EventStream::new();
    let mut tick = tokio::time::interval(Duration::from_millis(120));
    let (tx, mut rx) = mpsc::unbounded_channel::<BgEvent>();

    loop {
        terminal
            .draw(|f| ui::render(f, app))
            .map_err(|source| JbHttpError::Io {
                path: PathBuf::from("stdout"),
                source,
            })?;

        tokio::select! {
            _ = tick.tick() => {
                if app.running.is_some() {
                    app.spinner_tick = app.spinner_tick.wrapping_add(1);
                }
            }
            Some(bg) = rx.recv() => {
                match bg {
                    BgEvent::Outcome(outcome) => {
                        app.apply_outcome(*outcome);
                    }
                    BgEvent::Finished { global_vars, cookies, auth_manager, error } => {
                        app.session.global_vars = global_vars;
                        app.session.cookies = cookies;
                        app.session.auth_manager = auth_manager;
                        app.running = None;
                        if let Some(err) = error {
                            app.status_message = format!("Error: {err}");
                        }
                    }
                }
            }
            Some(ev) = events.next() => {
                if let Ok(Event::Key(key)) = ev {
                    match app.handle_key_event(key) {
                        AppAction::None => {}
                        AppAction::Quit => break,
                        AppAction::ReloadFile => app.reload_active_file(),
                        AppAction::OpenEditor => {
                            if let Some(path) = app.active_file_path.clone() {
                                open_in_editor(terminal, &path)?;
                                app.reload_active_file();
                            }
                        }
                        AppAction::RunSelected => {
                            if let Some(req) = app.current_request().cloned() {
                                let name = req.name.clone();
                                app.running = Some(name);
                                app.spinner_tick = 0;
                                let file = app.http_file.clone();
                                let mut session: ExecutionSession = app.session.clone();
                                let tx_clone = tx.clone();
                                tokio::spawn(async move {
                                    let res = session
                                        .execute_request(&file, &req, &IndexMap::new())
                                        .await;
                                    match res {
                                        Ok(outcome) => {
                                            let _ = tx_clone.send(BgEvent::Outcome(Box::new(outcome)));
                                            let _ = tx_clone.send(BgEvent::Finished {
                                                global_vars: session.global_vars,
                                                cookies: session.cookies,
                                                auth_manager: session.auth_manager,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = tx_clone.send(BgEvent::Finished {
                                                global_vars: session.global_vars,
                                                cookies: session.cookies,
                                                auth_manager: session.auth_manager,
                                                error: Some(e.to_string()),
                                            });
                                        }
                                    }
                                });
                            }
                        }
                        AppAction::RunAll => {
                            let req_count = app.requests().len();
                            if req_count > 0 {
                                app.running = Some(format!("all ({req_count} requests)"));
                                app.spinner_tick = 0;
                                let file = app.http_file.clone();
                                let mut session: ExecutionSession = app.session.clone();
                                let tx_clone = tx.clone();
                                tokio::spawn(async move {
                                    let mut last_err = None;
                                    match session.execute_file(&file, None, None).await {
                                        Ok(outcomes) => {
                                            for o in outcomes {
                                                let _ = tx_clone.send(BgEvent::Outcome(Box::new(o)));
                                            }
                                        }
                                        Err(e) => {
                                            last_err = Some(e.to_string());
                                        }
                                    }
                                    let _ = tx_clone.send(BgEvent::Finished {
                                        global_vars: session.global_vars,
                                        cookies: session.cookies,
                                        auth_manager: session.auth_manager,
                                        error: last_err,
                                    });
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

fn open_in_editor(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    path: &Path,
) -> Result<()> {
    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".to_string());

    let _ = Command::new(&editor).arg(path).status();

    let _ = enable_raw_mode();
    let _ = execute!(terminal.backend_mut(), EnterAlternateScreen);
    let _ = terminal.clear();
    Ok(())
}
