use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table};
use ratatui::Frame;

use crate::git::{self, RepoEntry};

/// Holds the application state.
pub struct App {
    pub entries: Vec<RepoEntry>,
    pub should_quit: bool,
}

impl App {
    pub fn new(entries: Vec<RepoEntry>) -> Self {
        Self {
            entries,
            should_quit: false,
        }
    }
}

/// Renders the file table into the terminal frame.
pub fn render(frame: &mut Frame, app: &App) {
    let header = Row::new(vec![
        Cell::from("Name"),
        Cell::from("Last Commit"),
        Cell::from("Last Modified"),
    ])
    .style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )
    .bottom_margin(1);

    let rows: Vec<Row> = app
        .entries
        .iter()
        .map(|entry| {
            let prefix = if entry.is_dir { "\u{1f4c1} " } else { "   " };
            let name = format!("{prefix}{}", entry.name);

            Row::new(vec![
                Cell::from(name),
                Cell::from(entry.last_commit_message.as_str()),
                Cell::from(git::format_relative_time(entry.last_commit_date)),
            ])
        })
        .collect();

    let widths = [
        Constraint::Percentage(30),
        Constraint::Percentage(50),
        Constraint::Percentage(20),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Repository Files "),
        )
        .column_spacing(2);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(frame.area());

    frame.render_widget(table, chunks[0]);

    let status = Paragraph::new("Esc: quit").style(Style::default().fg(Color::DarkGray));
    frame.render_widget(status, chunks[1]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_new_sets_should_quit_false() {
        let app = App::new(vec![]);
        assert!(!app.should_quit);
    }

    #[test]
    fn test_app_new_stores_entries() {
        let entries = vec![
            RepoEntry {
                name: "src".to_string(),
                is_dir: true,
                last_commit_message: "init".to_string(),
                last_commit_date: 0,
            },
            RepoEntry {
                name: "README.md".to_string(),
                is_dir: false,
                last_commit_message: "add readme".to_string(),
                last_commit_date: 1000,
            },
        ];

        let app = App::new(entries);
        assert_eq!(app.entries.len(), 2);
        assert_eq!(app.entries[0].name, "src");
        assert_eq!(app.entries[1].name, "README.md");
    }
}
