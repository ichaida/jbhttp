use crate::model::WsDirection;
use crate::tui::app::{
    display_rel, format_resolved_request, AppState, FocusPane, ModalState, RequestViewMode,
    ResponseTab,
};
use crate::tui::highlight::{highlight_http_source, highlight_response_body, method_color};
use indexmap::IndexMap;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Borders, Clear, List, ListItem, ListState, Paragraph, Tabs, Wrap,
};
use ratatui::Frame;

const SPINNER_FRAMES: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];

pub fn render(frame: &mut Frame, app: &AppState) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(1),
        ])
        .split(frame.area());

    render_header(frame, outer[0], app);

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(outer[1]);

    render_sidebar(frame, main_chunks[0], app);

    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(44), Constraint::Percentage(56)])
        .split(main_chunks[1]);

    render_request_pane(frame, right_chunks[0], app);
    render_response_pane(frame, right_chunks[1], app);

    render_footer(frame, outer[2], app);

    // Modals rendered on top
    match &app.modal {
        ModalState::None => {}
        ModalState::EnvPicker { selected } => render_env_picker(frame, app, *selected),
        ModalState::FilePicker { selected } => render_file_picker(frame, app, *selected),
        ModalState::CurlPreview { scroll } => render_curl_preview(frame, app, *scroll),
        ModalState::Help => render_help_modal(frame),
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &AppState) {
    let file_label = app
        .active_file_path
        .as_ref()
        .map(|p| display_rel(&app.workspace_dir, p))
        .unwrap_or_else(|| "<no file>".to_string());

    let env_label = app
        .session
        .options
        .env_name
        .as_deref()
        .unwrap_or("none");

    let mut spans = vec![
        Span::styled(
            " jbhttp ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled("File: ", Style::default().fg(Color::DarkGray)),
        Span::styled(file_label, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
        Span::raw("   "),
        Span::styled("Env: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!(" {env_label} "),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        Span::styled(
            format!("Globals: {}", app.session.global_vars.len()),
            Style::default().fg(Color::Green),
        ),
    ];

    if let Some(running_name) = &app.running {
        let spin = SPINNER_FRAMES[app.spinner_tick % SPINNER_FRAMES.len()];
        spans.push(Span::raw("   "));
        spans.push(Span::styled(
            format!("{spin} Running {running_name}..."),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let header = Paragraph::new(Line::from(spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" JetBrains HTTP Client "),
    );
    frame.render_widget(header, area);
}

fn render_sidebar(frame: &mut Frame, area: Rect, app: &AppState) {
    let reqs = app.requests();
    let items: Vec<ListItem> = reqs
        .iter()
        .map(|req| {
            let status_span = if let Some(outcome) = app.results.get(&req.index) {
                if outcome.is_success() {
                    Span::styled("✓ ", Style::default().fg(Color::Green))
                } else {
                    Span::styled("✗ ", Style::default().fg(Color::Red))
                }
            } else {
                Span::styled("· ", Style::default().fg(Color::DarkGray))
            };

            let short_method = match req.method.as_str() {
                "WEBSOCKET" => "WS   ",
                "GRAPHQL" => "GQL  ",
                "DELETE" => "DEL  ",
                "OPTIONS" => "OPT  ",
                other => other,
            };

            let method_padded = format!("{short_method:<5} ");
            let line = Line::from(vec![
                status_span,
                Span::styled(
                    method_padded,
                    Style::default()
                        .fg(method_color(&req.method))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(req.name.clone(), Style::default().fg(Color::White)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let border_style = pane_border_style(app.focus == FocusPane::Requests);
    let title = format!(" Requests ({}) ", reqs.len());
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border_style)
                .title(title),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    let mut state = ListState::default();
    if !reqs.is_empty() {
        state.select(Some(app.selected_request));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_request_pane(frame: &mut Frame, area: Rect, app: &AppState) {
    let border_style = pane_border_style(app.focus == FocusPane::RequestView);
    let mode_label = match app.request_view_mode {
        RequestViewMode::Source => "Source",
        RequestViewMode::Resolved => "Resolved",
    };

    let title = match app.current_request() {
        Some(req) => format!(" Request: {} [{mode_label}] (v toggle) ", req.name),
        None => format!(" Request [{mode_label}] "),
    };

    let lines = match app.current_request() {
        Some(req) => match app.request_view_mode {
            RequestViewMode::Source => highlight_http_source(&req.raw_source),
            RequestViewMode::Resolved => match app.resolved_preview() {
                Some(resolved) => highlight_http_source(&format_resolved_request(&resolved)),
                None => vec![Line::from("No request selected.")],
            },
        },
        None => vec![Line::from(Span::styled(
            "No requests in active file. Press 'f' to pick a .http file.",
            Style::default().fg(Color::DarkGray),
        ))],
    };

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border_style)
                .title(title),
        )
        .scroll((app.request_scroll, 0))
        .wrap(Wrap { trim: false });

    frame.render_widget(widget, area);
}

fn render_response_pane(frame: &mut Frame, area: Rect, app: &AppState) {
    let border_style = pane_border_style(app.focus == FocusPane::ResponseView);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(response_title(app));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);

    let tab_titles: Vec<Line> = ResponseTab::ALL
        .iter()
        .map(|t| Line::from(t.title()))
        .collect();
    let selected_tab = ResponseTab::ALL
        .iter()
        .position(|t| *t == app.response_tab)
        .unwrap_or(0);

    let tabs = Tabs::new(tab_titles)
        .select(selected_tab)
        .style(Style::default().fg(Color::DarkGray))
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        )
        .divider(" │ ");
    frame.render_widget(tabs, chunks[0]);

    let content_lines = match app.response_tab {
        ResponseTab::Body => render_body_tab_lines(app),
        ResponseTab::Headers => render_headers_tab_lines(app),
        ResponseTab::TestsAndLogs => render_tests_tab_lines(app),
        ResponseTab::Variables => render_variables_tab_lines(app),
        ResponseTab::Cookies => render_cookies_tab_lines(app),
    };

    let body_widget = Paragraph::new(content_lines)
        .scroll((app.response_scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(body_widget, chunks[1]);
}

fn response_title(app: &AppState) -> Line<'static> {
    let Some(outcome) = app.current_outcome() else {
        return Line::from(" Response (press Enter to run) ");
    };

    if let Some(err) = &outcome.error {
        return Line::from(vec![
            Span::raw(" Response "),
            Span::styled(
                format!(" ERROR: {} ", truncate(err, 48)),
                Style::default()
                    .fg(Color::White)
                    .bg(Color::Red)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
        ]);
    }

    let Some(resp) = &outcome.response else {
        return Line::from(" Response (dry run) ");
    };

    let status_color = match resp.status {
        100..=199 => Color::Cyan,
        200..=299 => Color::Green,
        300..=399 => Color::Yellow,
        400..=499 => Color::LightRed,
        _ => Color::Red,
    };

    let mut spans = vec![
        Span::raw(" Response "),
        Span::styled(
            format!(" {} {} ", resp.status, resp.status_text),
            Style::default()
                .fg(Color::Black)
                .bg(status_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {} ms  {} B ", resp.duration_ms, resp.body_bytes.len()),
            Style::default().fg(Color::DarkGray),
        ),
    ];

    if !outcome.tests.is_empty() {
        let passed = outcome.tests.iter().filter(|t| t.passed).count();
        let total = outcome.tests.len();
        let t_color = if passed == total {
            Color::Green
        } else {
            Color::Red
        };
        spans.push(Span::styled(
            format!(" Tests: {passed}/{total} "),
            Style::default().fg(t_color).add_modifier(Modifier::BOLD),
        ));
    }

    Line::from(spans)
}

fn render_body_tab_lines(app: &AppState) -> Vec<Line<'static>> {
    let Some(outcome) = app.current_outcome() else {
        return vec![Line::from(Span::styled(
            "Press Enter to execute the selected request, or R to run all requests.",
            Style::default().fg(Color::DarkGray),
        ))];
    };

    if let Some(err) = &outcome.error {
        return vec![
            Line::from(Span::styled(
                "Request failed:",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(err.clone(), Style::default().fg(Color::LightRed))),
        ];
    }

    let Some(resp) = &outcome.response else {
        return vec![Line::from("No response body.")];
    };

    // WebSocket transcript view
    if !resp.ws_messages.is_empty() {
        return resp
            .ws_messages
            .iter()
            .map(|entry| {
                let (prefix, color) = match entry.direction {
                    WsDirection::Sent => ("SENT >>> ", Color::Yellow),
                    WsDirection::Received => ("RECV <<< ", Color::Green),
                };
                Line::from(vec![
                    Span::styled(prefix, Style::default().fg(color).add_modifier(Modifier::BOLD)),
                    Span::styled(entry.message.clone(), Style::default().fg(Color::White)),
                ])
            })
            .collect();
    }

    let mut lines = highlight_response_body(&resp.body, resp.content_type.as_deref());
    if let Some(saved) = &outcome.saved_output_path {
        lines.insert(
            0,
            Line::from(Span::styled(
                format!("[Saved response to {}]", saved.display()),
                Style::default().fg(Color::Yellow),
            )),
        );
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "<empty body>",
            Style::default().fg(Color::DarkGray),
        )));
    }
    lines
}

fn render_headers_tab_lines(app: &AppState) -> Vec<Line<'static>> {
    let Some(resp) = app.current_outcome().and_then(|o| o.response.as_ref()) else {
        return vec![Line::from(Span::styled(
            "No response headers yet.",
            Style::default().fg(Color::DarkGray),
        ))];
    };

    resp.headers
        .iter()
        .map(|h| {
            Line::from(vec![
                Span::styled(
                    format!("{}: ", h.name),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(h.value.clone(), Style::default().fg(Color::White)),
            ])
        })
        .collect()
}

fn render_tests_tab_lines(app: &AppState) -> Vec<Line<'static>> {
    let Some(outcome) = app.current_outcome() else {
        return vec![Line::from(Span::styled(
            "Run a request to view client.test() assertions and client.log() output.",
            Style::default().fg(Color::DarkGray),
        ))];
    };

    let mut lines = Vec::new();
    if !outcome.tests.is_empty() {
        lines.push(Line::from(Span::styled(
            "Tests:",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )));
        for t in &outcome.tests {
            if t.passed {
                lines.push(Line::from(vec![
                    Span::styled("  ✓ ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::styled(t.name.clone(), Style::default().fg(Color::White)),
                ]));
            } else {
                lines.push(Line::from(vec![
                    Span::styled("  ✗ ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                    Span::styled(t.name.clone(), Style::default().fg(Color::LightRed)),
                ]));
                if let Some(err) = &t.error {
                    lines.push(Line::from(Span::styled(
                        format!("      {err}"),
                        Style::default().fg(Color::Red),
                    )));
                }
            }
        }
        lines.push(Line::from(""));
    }

    if !outcome.logs.is_empty() {
        lines.push(Line::from(Span::styled(
            "Script Logs:",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )));
        for l in &outcome.logs {
            lines.push(Line::from(Span::styled(
                format!("  {l}"),
                Style::default().fg(Color::White),
            )));
        }
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No tests or script logs recorded for this request.",
            Style::default().fg(Color::DarkGray),
        )));
    }
    lines
}

fn render_variables_tab_lines(app: &AppState) -> Vec<Line<'static>> {
    let snapshot = if let Some(req) = app.current_request() {
        app.session
            .build_variable_context(&app.http_file, req, &IndexMap::new(), &IndexMap::new())
            .snapshot()
    } else {
        Vec::new()
    };

    if snapshot.is_empty() {
        return vec![Line::from(Span::styled(
            "No variables loaded. Add http-client.env.json or @var = value declarations.",
            Style::default().fg(Color::DarkGray),
        ))];
    }

    let mut lines = Vec::with_capacity(snapshot.len() + 1);
    let has_private = snapshot.iter().any(|(_, _, src)| *src == "private-env");
    if has_private {
        let hint = if app.reveal_secrets {
            "Private secrets visible — press 's' to mask"
        } else {
            "Private secrets masked — press 's' to reveal"
        };
        lines.push(Line::from(Span::styled(
            hint,
            Style::default().fg(Color::Yellow),
        )));
    }

    for (k, v, src) in snapshot {
        let is_private = src == "private-env";
        let display_val = if is_private && !app.reveal_secrets {
            "••••••••".to_string()
        } else {
            v
        };
        let val_style = if is_private && !app.reveal_secrets {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::Green)
        };
        lines.push(Line::from(vec![
            Span::styled(format!("[{src:<13}] "), Style::default().fg(Color::DarkGray)),
            Span::styled(
                k,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" = ", Style::default().fg(Color::DarkGray)),
            Span::styled(display_val, val_style),
        ]));
    }
    lines
}

fn render_cookies_tab_lines(app: &AppState) -> Vec<Line<'static>> {
    if app.session.cookies.entries.is_empty() {
        return vec![Line::from(Span::styled(
            "Cookie jar is empty.",
            Style::default().fg(Color::DarkGray),
        ))];
    }

    app.session
        .cookies
        .entries
        .iter()
        .map(|c| {
            Line::from(vec![
                Span::styled(
                    format!("{}{}  ", c.domain, c.path),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    c.name.clone(),
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                ),
                Span::styled("=", Style::default().fg(Color::DarkGray)),
                Span::styled(c.value.clone(), Style::default().fg(Color::White)),
            ])
        })
        .collect()
}

fn render_footer(frame: &mut Frame, area: Rect, app: &AppState) {
    let hints = " Enter:Run  R:RunAll  e:Env  f:Files  v:Resolved  c:cURL  E:$EDITOR  r:Reload  1-5:Tabs  Tab:Pane  ?:Help  q:Quit ";
    let status = if app.status_message.is_empty() {
        hints.to_string()
    } else {
        format!(" {}  │ {}", app.status_message, hints)
    };
    let footer = Paragraph::new(status).style(
        Style::default()
            .fg(Color::Black)
            .bg(Color::Gray),
    );
    frame.render_widget(footer, area);
}

fn render_env_picker(frame: &mut Frame, app: &AppState, selected: usize) {
    let area = centered_rect(44, 45, frame.area());
    frame.render_widget(Clear, area);

    let choices = app.env_choices();
    let items: Vec<ListItem> = choices
        .iter()
        .map(|c| {
            let label = match c {
                None => "(none)".to_string(),
                Some(name) => {
                    let count = app.session.env_store.merged_vars(Some(name)).len();
                    format!("{name}  ({count} vars)")
                }
            };
            ListItem::new(label)
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(" Select Environment (Enter / Esc) "),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    let mut state = ListState::default();
    if !choices.is_empty() {
        state.select(Some(selected.min(choices.len() - 1)));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_file_picker(frame: &mut Frame, app: &AppState, selected: usize) {
    let area = centered_rect(60, 55, frame.area());
    frame.render_widget(Clear, area);

    let items: Vec<ListItem> = if app.discovered_files.is_empty() {
        vec![ListItem::new("No .http or .rest files found")]
    } else {
        app.discovered_files
            .iter()
            .map(|p| ListItem::new(display_rel(&app.workspace_dir, p)))
            .collect()
    };

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Open .http / .rest File (Enter / Esc) "),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    let mut state = ListState::default();
    if !app.discovered_files.is_empty() {
        state.select(Some(selected.min(app.discovered_files.len() - 1)));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_curl_preview(frame: &mut Frame, app: &AppState, scroll: u16) {
    let area = centered_rect(76, 55, frame.area());
    frame.render_widget(Clear, area);

    let curl = app.current_curl();
    let widget = Paragraph::new(curl)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Green))
                .title(" cURL Preview (j/k scroll, Esc close) "),
        )
        .scroll((scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, area);
}

fn render_help_modal(frame: &mut Frame) {
    let area = centered_rect(62, 65, frame.area());
    frame.render_widget(Clear, area);

    let lines = vec![
        Line::from(Span::styled(
            "Navigation & Focus",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )),
        Line::from("  j / k or ↑ / ↓     Move selection or scroll active pane"),
        Line::from("  Tab / Shift+Tab    Cycle focus (Requests → Request → Response)"),
        Line::from("  1 - 5 or [ / ]     Switch response tabs"),
        Line::from(""),
        Line::from(Span::styled(
            "Execution & Editing",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )),
        Line::from("  Enter / Space      Run selected request"),
        Line::from("  R                  Run all requests in file sequentially"),
        Line::from("  v                  Toggle Request Source vs Resolved preview"),
        Line::from("  E                  Open active .http file in $EDITOR & reload"),
        Line::from("  r                  Reload active .http file from disk"),
        Line::from(""),
        Line::from(Span::styled(
            "Pickers & Tools",
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
        )),
        Line::from("  e                  Switch environment (http-client.env.json)"),
        Line::from("  f                  Switch .http / .rest file"),
        Line::from("  c                  Export selected request as cURL"),
        Line::from("  s                  Toggle reveal/mask private env secrets"),
        Line::from("  ? / q / Ctrl+C     Toggle help / Quit"),
    ];

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Magenta))
                .title(" jbhttp Keyboard Shortcuts (Esc to close) "),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, area);
}

fn pane_border_style(focused: bool) -> Style {
    if focused {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}
