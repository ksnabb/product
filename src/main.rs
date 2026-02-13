mod config;
mod git;
mod history;
mod init;
mod issues;
mod ui;
mod watcher;

use std::path::PathBuf;
use std::time::Duration;

use clap::{Parser, Subcommand};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ui::{App, Tab};

#[derive(Parser)]
#[command(name = "product", about = "Terminal UI for browsing git repositories")]
struct Cli {
    /// Path to the repository (defaults to current directory)
    path: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize a repository for use with product
    Init {
        /// Path to the repository (defaults to current directory)
        path: Option<PathBuf>,
    },
}

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();

    match cli.command {
        Some(Command::Init { path }) => {
            let path = path.unwrap_or_else(|| {
                std::env::current_dir().expect("cannot access current directory")
            });
            init::init(&path)
        }
        None => {
            let path = cli.path.unwrap_or_else(|| {
                std::env::current_dir().expect("cannot access current directory")
            });
            run_tui(path)
        }
    }
}

fn run_tui(path: PathBuf) -> color_eyre::Result<()> {
    let entries = git::get_repo_entries(&path)?;
    let config = config::load_config(&path);
    let mut issues = issues::get_issues(&path);

    if let Some(status_field) = config.issue_fields.iter().find(|f| f.name == "status") {
        issues::sort_issues_by_field(&mut issues, "status", &status_field.values);
    }
    if let Some(priority_field) = config.issue_fields.iter().find(|f| f.name == "priority") {
        issues::sort_issues_by_field(&mut issues, "priority", &priority_field.values);
    }

    let mut commits = history::get_commits(&path).unwrap_or_default();
    history::compute_graph(&mut commits);

    let refresh_rx = watcher::spawn_watcher(&path);

    let mut terminal = ratatui::init();
    let mut app = App::new(entries, path, issues, commits, config);

    let result = run(&mut terminal, &mut app, &refresh_rx);

    ratatui::restore();

    result
}

/// Main event loop: draw the UI, poll for input, handle quit.
fn run(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut App,
    refresh_rx: &std::sync::mpsc::Receiver<watcher::RefreshSignal>,
) -> color_eyre::Result<()> {
    loop {
        terminal.draw(|frame| ui::render(frame, app))?;

        // Check for filesystem changes (non-blocking)
        while let Ok(signal) = refresh_rx.try_recv() {
            match signal {
                watcher::RefreshSignal::Files => {
                    if let Ok(entries) = git::get_repo_entries_at(&app.repo_path, &app.current_dir) {
                        app.refresh_entries(entries);
                    }
                }
                watcher::RefreshSignal::Issues => {
                    let mut new_issues = issues::get_issues(&app.repo_path);
                    if let Some(status_field) = app.config.issue_fields.iter().find(|f| f.name == "status") {
                        issues::sort_issues_by_field(&mut new_issues, "status", &status_field.values);
                    }
                    if let Some(priority_field) = app.config.issue_fields.iter().find(|f| f.name == "priority") {
                        issues::sort_issues_by_field(&mut new_issues, "priority", &priority_field.values);
                    }
                    app.refresh_issues(new_issues);
                }
                watcher::RefreshSignal::History => {
                    let mut new_commits = history::get_commits(&app.repo_path).unwrap_or_default();
                    history::compute_graph(&mut new_commits);
                    app.refresh_commits(new_commits);
                }
            }
        }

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
