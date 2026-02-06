use ratatui::layout::Constraint;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Cell, Row, Table};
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

    frame.render_widget(table, frame.area());
}
