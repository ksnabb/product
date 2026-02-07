use std::path::PathBuf;

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState};
use ratatui::Frame;

use crate::git::{self, RepoEntry};

/// Holds the application state.
pub struct App {
    pub entries: Vec<RepoEntry>,
    pub should_quit: bool,
    pub repo_path: PathBuf,
    pub current_dir: PathBuf,
    pub table_state: TableState,
}

impl App {
    pub fn new(entries: Vec<RepoEntry>, repo_path: PathBuf) -> Self {
        let mut table_state = TableState::default();
        if !entries.is_empty() {
            table_state.select_first();
        }
        Self {
            entries,
            should_quit: false,
            repo_path,
            current_dir: PathBuf::new(),
            table_state,
        }
    }

    pub fn move_up(&mut self) {
        self.table_state.select_previous();
    }

    pub fn move_down(&mut self) {
        self.table_state.select_next();
    }

    pub fn navigate_into(&mut self) -> color_eyre::Result<()> {
        if let Some(i) = self.table_state.selected()
            && i < self.entries.len() && self.entries[i].is_dir
        {
            let dir_name = self.entries[i].name.clone();
            let new_dir = self.current_dir.join(&dir_name);
            let new_entries = git::get_repo_entries_at(&self.repo_path, &new_dir)?;
            self.current_dir = new_dir;
            self.entries = new_entries;
            self.table_state = TableState::default();
            if !self.entries.is_empty() {
                self.table_state.select_first();
            }
        }
        Ok(())
    }

    pub fn navigate_up(&mut self) -> color_eyre::Result<()> {
        if self.current_dir.as_os_str().is_empty() {
            return Ok(());
        }
        let new_dir = self.current_dir.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default();
        let new_entries = git::get_repo_entries_at(&self.repo_path, &new_dir)?;
        self.current_dir = new_dir;
        self.entries = new_entries;
        self.table_state = TableState::default();
        if !self.entries.is_empty() {
            self.table_state.select_first();
        }
        Ok(())
    }
}

/// Renders the file table into the terminal frame.
pub fn render(frame: &mut Frame, app: &mut App) {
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

    let title = if app.current_dir.as_os_str().is_empty() {
        " Repository Files ".to_string()
    } else {
        format!(" /{} ", app.current_dir.display())
    };

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title),
        )
        .column_spacing(2)
        .row_highlight_style(
            Style::default()
                .add_modifier(Modifier::REVERSED),
        );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(frame.area());

    frame.render_stateful_widget(table, chunks[0], &mut app.table_state);

    let status = Paragraph::new("\u{2191}\u{2193}: navigate  \u{2192}: open folder  \u{2190}: back  Esc: quit")
        .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(status, chunks[1]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_new_sets_should_quit_false() {
        let app = App::new(vec![], PathBuf::new());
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

        let app = App::new(entries, PathBuf::new());
        assert_eq!(app.entries.len(), 2);
        assert_eq!(app.entries[0].name, "src");
        assert_eq!(app.entries[1].name, "README.md");
    }

    #[test]
    fn test_move_down_advances_selection() {
        let entries = vec![
            RepoEntry {
                name: "a.txt".to_string(),
                is_dir: false,
                last_commit_message: "msg".to_string(),
                last_commit_date: 0,
            },
            RepoEntry {
                name: "b.txt".to_string(),
                is_dir: false,
                last_commit_message: "msg".to_string(),
                last_commit_date: 0,
            },
        ];
        let mut app = App::new(entries, std::path::PathBuf::new());
        assert_eq!(app.table_state.selected(), Some(0));
        app.move_down();
        assert_eq!(app.table_state.selected(), Some(1));
    }

    #[test]
    fn test_move_up_at_top_stays() {
        let entries = vec![
            RepoEntry {
                name: "a.txt".to_string(),
                is_dir: false,
                last_commit_message: "msg".to_string(),
                last_commit_date: 0,
            },
        ];
        let mut app = App::new(entries, std::path::PathBuf::new());
        assert_eq!(app.table_state.selected(), Some(0));
        app.move_up();
        assert_eq!(app.table_state.selected(), Some(0));
    }
}
