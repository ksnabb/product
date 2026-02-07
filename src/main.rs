mod git;
mod issues;
mod ui;

use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ui::App;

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
    let issues = issues::get_issues(&path);

    // Enter alternate screen and raw mode
    let mut terminal = ratatui::init();
    let mut app = App::new(entries, path, issues);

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
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
                    KeyCode::Up => app.move_up(),
                    KeyCode::Down => app.move_down(),
                    KeyCode::Right => { let _ = app.navigate_into(); }
                    KeyCode::Left => { let _ = app.navigate_up(); }
                    _ => {}
                }
            }
        }

        if app.should_quit {
            return Ok(());
        }
    }
}
