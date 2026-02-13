mod config;
mod git;
mod history;
mod init;
mod issues;
mod ui;

use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ui::{App, Tab};

fn main() -> color_eyre::Result<()> {
    // Install color-eyre FIRST — its panic hook must be installed before
    // ratatui's, so the chain is: restore terminal -> print error report.
    color_eyre::install()?;

    // Determine repository path from args or use current directory
    let path = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().expect("cannot access current directory"));

    // Load git data before entering the TUI — errors print normally to stderr
    let entries = git::get_repo_entries(&path)?;
    let config = config::load_config(&path);
    let mut issues = issues::get_issues(&path);

    // Sort issues: first by status (secondary), then by priority (primary).
    // Rust's stable sort preserves relative order, so the last sort wins as primary.
    if let Some(status_field) = config.issue_fields.iter().find(|f| f.name == "status") {
        issues::sort_issues_by_field(&mut issues, "status", &status_field.values);
    }
    if let Some(priority_field) = config.issue_fields.iter().find(|f| f.name == "priority") {
        issues::sort_issues_by_field(&mut issues, "priority", &priority_field.values);
    }

    let mut commits = history::get_commits(&path).unwrap_or_default();
    history::compute_graph(&mut commits);

    // Enter alternate screen and raw mode
    let mut terminal = ratatui::init();
    let mut app = App::new(entries, path, issues, commits, config);

    // Run the event loop; capture the result so we can restore first
    let result = run(&mut terminal, &mut app);

    // Always restore the terminal, even if the event loop returned an error
    ratatui::restore();

    result
}

/// Main event loop: draw the UI, poll for input, handle quit.
fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> color_eyre::Result<()> {
    loop {
        terminal.draw(|frame| ui::render(frame, app))?;

        // Poll with a timeout to keep CPU usage low
        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
        {
            // Only handle press events (some terminals send press + release)
            if key.kind == KeyEventKind::Press {
                // Page height for PageUp/PageDown (content area minus borders)
                let page_height = terminal.size().map_or(20, |s| s.height.saturating_sub(4));

                match key.code {
                    KeyCode::Char('q') => app.should_quit = true,
                    KeyCode::Esc => match &app.current_tab {
                        Tab::Issues if app.viewing_issue.is_some() => app.close_issue(),
                        Tab::Files if app.viewing_file.is_some() => app.close_file(),
                        Tab::History if app.viewing_commit.is_some() => app.close_commit(),
                        _ => app.should_quit = true,
                    },
                    KeyCode::Tab => {
                        if app.viewing_issue.is_none() && app.viewing_file.is_none() && app.viewing_commit.is_none() {
                            app.switch_tab();
                        }
                    }
                    KeyCode::Up => match &app.current_tab {
                        Tab::Issues if app.viewing_issue.is_some() => {
                            app.issue_scroll = app.issue_scroll.saturating_sub(1);
                        }
                        Tab::Issues => app.issues_table_state.select_previous(),
                        Tab::Files if app.viewing_file.is_some() => {
                            app.file_scroll = app.file_scroll.saturating_sub(1);
                        }
                        Tab::Files => app.move_up(),
                        Tab::History if app.viewing_commit.is_some() => {
                            app.commit_scroll = app.commit_scroll.saturating_sub(1);
                        }
                        Tab::History => app.history_table_state.select_previous(),
                    },
                    KeyCode::Down => match &app.current_tab {
                        Tab::Issues if app.viewing_issue.is_some() => {
                            app.issue_scroll = app.issue_scroll.saturating_add(1);
                        }
                        Tab::Issues => app.issues_table_state.select_next(),
                        Tab::Files if app.viewing_file.is_some() => {
                            app.file_scroll = app.file_scroll.saturating_add(1);
                        }
                        Tab::Files => app.move_down(),
                        Tab::History if app.viewing_commit.is_some() => {
                            app.commit_scroll = app.commit_scroll.saturating_add(1);
                        }
                        Tab::History => app.history_table_state.select_next(),
                    },
                    KeyCode::Right | KeyCode::Enter => match &app.current_tab {
                        Tab::Issues if app.viewing_issue.is_none() => {
                            if let Ok(editor) = std::env::var("EDITOR") {
                                if let Some(path) = app.selected_issue_path() {
                                    let path = path.to_path_buf();
                                    ratatui::restore();
                                    let _ = std::process::Command::new(&editor)
                                        .arg(&path)
                                        .status();
                                    *terminal = ratatui::init();
                                }
                            } else {
                                let _ = app.open_issue();
                            }
                        }
                        Tab::Files if app.viewing_file.is_none() => {
                            if app.table_state.selected().is_some_and(|i| {
                                i < app.entries.len() && app.entries[i].is_dir
                            }) {
                                let _ = app.navigate_into();
                            } else if let Ok(editor) = std::env::var("EDITOR") {
                                if let Some(path) = app.selected_file_path() {
                                    ratatui::restore();
                                    let _ = std::process::Command::new(&editor)
                                        .arg(&path)
                                        .status();
                                    *terminal = ratatui::init();
                                }
                            } else {
                                let _ = app.open_file();
                            }
                        }
                        Tab::History if app.viewing_commit.is_none() => {
                            let _ = app.open_commit();
                        }
                        _ => {}
                    },
                    KeyCode::Left => match &app.current_tab {
                        Tab::Issues if app.viewing_issue.is_some() => app.close_issue(),
                        Tab::Files if app.viewing_file.is_some() => app.close_file(),
                        Tab::Files => {
                            let _ = app.navigate_up();
                        }
                        Tab::History if app.viewing_commit.is_some() => app.close_commit(),
                        _ => {}
                    },
                    KeyCode::PageUp => match &app.current_tab {
                        Tab::Issues if app.viewing_issue.is_some() => {
                            app.issue_scroll = app.issue_scroll.saturating_sub(page_height);
                        }
                        Tab::Files if app.viewing_file.is_some() => {
                            app.file_scroll = app.file_scroll.saturating_sub(page_height);
                        }
                        Tab::History if app.viewing_commit.is_some() => {
                            app.commit_scroll = app.commit_scroll.saturating_sub(page_height);
                        }
                        _ => {}
                    },
                    KeyCode::PageDown => match &app.current_tab {
                        Tab::Issues if app.viewing_issue.is_some() => {
                            app.issue_scroll = app.issue_scroll.saturating_add(page_height);
                        }
                        Tab::Files if app.viewing_file.is_some() => {
                            app.file_scroll = app.file_scroll.saturating_add(page_height);
                        }
                        Tab::History if app.viewing_commit.is_some() => {
                            app.commit_scroll = app.commit_scroll.saturating_add(page_height);
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
        }

        if app.should_quit {
            return Ok(());
        }
    }
}
