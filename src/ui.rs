use std::path::PathBuf;

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Tabs};
use ratatui::Frame;

use crate::config::ProjectConfig;
use crate::git::{self, RepoEntry};
use crate::issues::{self, Issue};

pub enum Tab {
    Files,
    Issues,
    History,
}

/// Holds the application state.
pub struct App {
    pub entries: Vec<RepoEntry>,
    pub should_quit: bool,
    pub repo_path: PathBuf,
    pub current_dir: PathBuf,
    pub table_state: TableState,
    pub current_tab: Tab,
    pub issues: Vec<Issue>,
    pub issues_table_state: TableState,
    pub viewing_issue: Option<String>,
    pub issue_scroll: u16,
    pub viewing_file: Option<String>,
    pub viewing_file_name: Option<String>,
    pub file_scroll: u16,
    pub commits: Vec<crate::history::CommitEntry>,
    pub history_table_state: TableState,
    pub viewing_commit: Option<String>,
    pub commit_scroll: u16,
    pub config: ProjectConfig,
}

impl App {
    pub fn new(entries: Vec<RepoEntry>, repo_path: PathBuf, issues: Vec<Issue>, commits: Vec<crate::history::CommitEntry>, config: ProjectConfig) -> Self {
        let mut table_state = TableState::default();
        if !entries.is_empty() {
            table_state.select_first();
        }
        let mut issues_table_state = TableState::default();
        if !issues.is_empty() {
            issues_table_state.select_first();
        }
        let mut history_table_state = TableState::default();
        if !commits.is_empty() {
            history_table_state.select_first();
        }
        Self {
            entries,
            should_quit: false,
            repo_path,
            current_dir: PathBuf::new(),
            table_state,
            current_tab: Tab::Files,
            issues,
            issues_table_state,
            viewing_issue: None,
            issue_scroll: 0,
            viewing_file: None,
            viewing_file_name: None,
            file_scroll: 0,
            commits,
            history_table_state,
            viewing_commit: None,
            commit_scroll: 0,
            config,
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
            && i < self.entries.len()
            && self.entries[i].is_dir
        {
            let new_dir = self.current_dir.join(&self.entries[i].name);
            let entries = git::get_repo_entries_at(&self.repo_path, &new_dir)?;
            self.set_entries(entries, new_dir);
        }
        Ok(())
    }

    pub fn navigate_up(&mut self) -> color_eyre::Result<()> {
        if self.current_dir.as_os_str().is_empty() {
            return Ok(());
        }
        let new_dir = self.current_dir.parent().map_or_else(PathBuf::new, PathBuf::from);
        let entries = git::get_repo_entries_at(&self.repo_path, &new_dir)?;
        self.set_entries(entries, new_dir);
        Ok(())
    }

    /// Replaces the current entries and resets selection to the first row.
    fn set_entries(&mut self, entries: Vec<RepoEntry>, current_dir: PathBuf) {
        self.entries = entries;
        self.current_dir = current_dir;
        self.table_state = TableState::default();
        if !self.entries.is_empty() {
            self.table_state.select_first();
        }
    }

    pub fn switch_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Files => Tab::Issues,
            Tab::Issues => Tab::History,
            Tab::History => Tab::Files,
        };
    }

    pub fn selected_issue_path(&self) -> Option<&std::path::Path> {
        if let Some(i) = self.issues_table_state.selected()
            && i < self.issues.len()
        {
            Some(&self.issues[i].path)
        } else {
            None
        }
    }

    pub fn open_issue(&mut self) -> color_eyre::Result<()> {
        if let Some(i) = self.issues_table_state.selected()
            && i < self.issues.len()
        {
            let content = issues::get_issue_content(&self.issues[i].path)?;
            self.viewing_issue = Some(content);
            self.issue_scroll = 0;
        }
        Ok(())
    }

    pub fn close_issue(&mut self) {
        self.viewing_issue = None;
        self.issue_scroll = 0;
    }

    pub fn selected_file_path(&self) -> Option<PathBuf> {
        if let Some(i) = self.table_state.selected()
            && i < self.entries.len()
            && !self.entries[i].is_dir
        {
            Some(self.repo_path.join(&self.current_dir).join(&self.entries[i].name))
        } else {
            None
        }
    }

    pub fn open_file(&mut self) -> color_eyre::Result<()> {
        if let Some(i) = self.table_state.selected()
            && i < self.entries.len()
            && !self.entries[i].is_dir
        {
            let file_path = self.repo_path.join(&self.current_dir).join(&self.entries[i].name);
            if let Some(content) = git::read_file_content(&file_path)? {
                self.viewing_file_name = Some(self.entries[i].name.clone());
                self.viewing_file = Some(content);
                self.file_scroll = 0;
            }
        }
        Ok(())
    }

    pub fn close_file(&mut self) {
        self.viewing_file = None;
        self.viewing_file_name = None;
        self.file_scroll = 0;
    }

    pub fn open_commit(&mut self) -> color_eyre::Result<()> {
        if let Some(i) = self.history_table_state.selected()
            && i < self.commits.len()
        {
            let detail = crate::history::get_commit_detail(&self.repo_path, &self.commits[i].oid)?;
            self.viewing_commit = Some(detail);
            self.commit_scroll = 0;
        }
        Ok(())
    }

    pub fn close_commit(&mut self) {
        self.viewing_commit = None;
        self.commit_scroll = 0;
    }

    /// Returns the project name from config, falling back to the repo folder name.
    pub fn project_name(&self) -> &str {
        if let Some(name) = &self.config.name {
            return name;
        }
        self.repo_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project")
    }

    /// Replace entries, clamping selection to new length.
    pub fn refresh_entries(&mut self, entries: Vec<RepoEntry>) {
        let selected = self.table_state.selected();
        self.entries = entries;
        if self.entries.is_empty() {
            self.table_state.select(None);
        } else if let Some(i) = selected
            && i >= self.entries.len()
        {
            self.table_state.select(Some(self.entries.len() - 1));
        }
    }

    /// Replace issues, clamping selection to new length.
    pub fn refresh_issues(&mut self, issues: Vec<Issue>) {
        let selected = self.issues_table_state.selected();
        self.issues = issues;
        if self.issues.is_empty() {
            self.issues_table_state.select(None);
        } else if let Some(i) = selected
            && i >= self.issues.len()
        {
            self.issues_table_state.select(Some(self.issues.len() - 1));
        }
    }

    /// Replace commits, clamping selection to new length.
    pub fn refresh_commits(&mut self, commits: Vec<crate::history::CommitEntry>) {
        let selected = self.history_table_state.selected();
        self.commits = commits;
        if self.commits.is_empty() {
            self.history_table_state.select(None);
        } else if let Some(i) = selected
            && i >= self.commits.len()
        {
            self.history_table_state.select(Some(self.commits.len() - 1));
        }
    }
}

pub fn render(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(frame.area());

    // Tab bar with project name
    let tab_bar_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(app.project_name().len() as u16 + 2),
            Constraint::Min(1),
        ])
        .split(chunks[0]);

    let project_label = Paragraph::new(app.project_name())
        .style(Style::default().add_modifier(Modifier::BOLD));
    frame.render_widget(project_label, tab_bar_layout[0]);

    let tab_titles = vec![Line::from("Files"), Line::from("Issues"), Line::from("History")];
    let selected_tab = match app.current_tab {
        Tab::Files => 0,
        Tab::Issues => 1,
        Tab::History => 2,
    };
    let tabs = Tabs::new(tab_titles)
        .select(selected_tab)
        .highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD | Modifier::REVERSED),
        );
    frame.render_widget(tabs, tab_bar_layout[1]);

    // Main content
    match app.current_tab {
        Tab::Files => {
            if app.viewing_file.is_some() {
                render_file_detail(frame, app, chunks[1]);
            } else {
                render_files(frame, app, chunks[1]);
            }
        }
        Tab::Issues => {
            if app.viewing_issue.is_some() {
                render_issue_detail(frame, app, chunks[1]);
            } else {
                render_issues_list(frame, app, chunks[1]);
            }
        }
        Tab::History => {
            if app.viewing_commit.is_some() {
                render_commit_detail(frame, app, chunks[1]);
            } else {
                render_history_list(frame, app, chunks[1]);
            }
        }
    }

    // Status bar
    let status_text = match app.current_tab {
        Tab::Files => {
            if app.viewing_file.is_some() {
                "\u{2191}\u{2193}: scroll  PgUp/PgDn: page  \u{2190}/Esc: back  q: quit"
            } else {
                "\u{2191}\u{2193}: navigate  \u{2192}/Enter: open  \u{2190}: back  Tab: issues  q: quit"
            }
        }
        Tab::Issues => {
            if app.viewing_issue.is_some() {
                "\u{2191}\u{2193}: scroll  PgUp/PgDn: page  \u{2190}/Esc: back  q: quit"
            } else {
                "\u{2191}\u{2193}: navigate  \u{2192}/Enter: open  Tab: history  q: quit"
            }
        }
        Tab::History => {
            if app.viewing_commit.is_some() {
                "\u{2191}\u{2193}: scroll  PgUp/PgDn: page  \u{2190}/Esc: back  q: quit"
            } else {
                "\u{2191}\u{2193}: navigate  \u{2192}/Enter: open  Tab: files  q: quit"
            }
        }
    };
    let status = Paragraph::new(status_text)
        .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(status, chunks[2]);
}

fn render_files(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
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

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn render_issues_list(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
    // Build column headers: Title + each configured field
    let mut header_cells = vec![Cell::from("Title")];
    for field in &app.config.issue_fields {
        // Capitalize first letter of field name
        let label = {
            let mut chars = field.name.chars();
            match chars.next() {
                None => String::new(),
                Some(c) => c.to_uppercase().to_string() + chars.as_str(),
            }
        };
        header_cells.push(Cell::from(label));
    }
    let header = Row::new(header_cells)
        .style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .bottom_margin(1);

    let rows: Vec<Row> = app
        .issues
        .iter()
        .map(|issue| {
            let mut cells = vec![Cell::from(issue.title.as_str())];
            for field in &app.config.issue_fields {
                let value = issue
                    .metadata
                    .get(&field.name)
                    .map(String::as_str)
                    .unwrap_or(&field.default);
                cells.push(Cell::from(value.to_string()));
            }
            Row::new(cells)
        })
        .collect();

    // Build column widths: title gets remaining space, each field gets a fixed width
    let field_count = app.config.issue_fields.len();
    let mut widths: Vec<Constraint> = Vec::with_capacity(1 + field_count);
    widths.push(Constraint::Percentage(if field_count == 0 { 100 } else { 60 }));
    let field_pct = if field_count > 0 { 40 / field_count as u16 } else { 0 };
    for _ in 0..field_count {
        widths.push(Constraint::Percentage(field_pct));
    }

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Issues "),
        )
        .row_highlight_style(
            Style::default()
                .add_modifier(Modifier::REVERSED),
        );

    frame.render_stateful_widget(table, area, &mut app.issues_table_state);
}

fn render_file_detail(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
    let content = app.viewing_file.as_deref().unwrap_or("");
    let title = match &app.viewing_file_name {
        Some(name) => format!(" {} ", name),
        None => " File ".to_string(),
    };
    let paragraph = Paragraph::new(content)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title),
        )
        .scroll((app.file_scroll, 0));

    frame.render_widget(paragraph, area);
}

fn render_issue_detail(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
    let content = app.viewing_issue.as_deref().unwrap_or("");
    let paragraph = Paragraph::new(content)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Issue "),
        )
        .scroll((app.issue_scroll, 0));

    frame.render_widget(paragraph, area);
}

fn render_history_list(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
    if app.commits.is_empty() {
        let paragraph = Paragraph::new("No commits")
            .block(Block::default().borders(Borders::ALL).title(" History "));
        frame.render_widget(paragraph, area);
        return;
    }

    let header = Row::new(vec![
        Cell::from("Graph"),
        Cell::from("Hash"),
        Cell::from("Message"),
        Cell::from("Author"),
        Cell::from("Date"),
    ])
    .style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )
    .bottom_margin(1);

    let rows: Vec<Row> = app
        .commits
        .iter()
        .map(|c| {
            let refs_str = if c.refs.is_empty() {
                String::new()
            } else {
                format!(" ({})", c.refs.join(", "))
            };
            Row::new(vec![
                Cell::from(c.graph_line.as_str()),
                Cell::from(c.short_id.as_str())
                    .style(Style::default().fg(Color::Yellow)),
                Cell::from(format!("{}{refs_str}", c.summary)),
                Cell::from(c.author.as_str()),
                Cell::from(crate::git::format_relative_time(c.timestamp)),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(12),
        Constraint::Length(9),
        Constraint::Percentage(45),
        Constraint::Percentage(20),
        Constraint::Percentage(15),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" History "),
        )
        .column_spacing(1)
        .row_highlight_style(
            Style::default()
                .add_modifier(Modifier::REVERSED),
        );

    frame.render_stateful_widget(table, area, &mut app.history_table_state);
}

fn render_commit_detail(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
    let content = app.viewing_commit.as_deref().unwrap_or("");
    let paragraph = Paragraph::new(content)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Commit "),
        )
        .scroll((app.commit_scroll, 0));
    frame.render_widget(paragraph, area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_new_sets_should_quit_false() {
        let app = App::new(vec![], PathBuf::new(), vec![], vec![], ProjectConfig::default());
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

        let app = App::new(entries, PathBuf::new(), vec![], vec![], ProjectConfig::default());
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
        let mut app = App::new(entries, std::path::PathBuf::new(), vec![], vec![], ProjectConfig::default());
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
        let mut app = App::new(entries, std::path::PathBuf::new(), vec![], vec![], ProjectConfig::default());
        assert_eq!(app.table_state.selected(), Some(0));
        app.move_up();
        assert_eq!(app.table_state.selected(), Some(0));
    }

    #[test]
    fn test_switch_tab_includes_history() {
        let mut app = App::new(vec![], PathBuf::new(), vec![], vec![], ProjectConfig::default());
        assert!(matches!(app.current_tab, Tab::Files));
        app.switch_tab();
        assert!(matches!(app.current_tab, Tab::Issues));
        app.switch_tab();
        assert!(matches!(app.current_tab, Tab::History));
        app.switch_tab();
        assert!(matches!(app.current_tab, Tab::Files));
    }

    #[test]
    fn test_open_and_close_issue() {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let issue_path = dir.path().join("test.md");
        std::fs::write(&issue_path, "# Test Issue\n\nSome content here.").unwrap();

        let issues = vec![Issue {
            title: "# Test Issue".to_string(),
            path: issue_path,
            metadata: std::collections::HashMap::new(),
        }];
        let mut app = App::new(vec![], PathBuf::new(), issues, vec![], ProjectConfig::default());
        app.current_tab = Tab::Issues;
        assert!(app.viewing_issue.is_none());

        app.open_issue().unwrap();
        assert_eq!(app.viewing_issue.as_deref(), Some("# Test Issue\n\nSome content here."));

        app.close_issue();
        assert!(app.viewing_issue.is_none());
    }

    #[test]
    fn test_refresh_entries_clamps_selection() {
        let entries = vec![
            RepoEntry { name: "a.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
            RepoEntry { name: "b.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
            RepoEntry { name: "c.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
        ];
        let mut app = App::new(entries, PathBuf::new(), vec![], vec![], ProjectConfig::default());
        // Select last item
        app.table_state.select(Some(2));

        // Refresh with fewer entries — selection should clamp
        let new_entries = vec![
            RepoEntry { name: "a.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
        ];
        app.refresh_entries(new_entries);
        assert_eq!(app.table_state.selected(), Some(0));
        assert_eq!(app.entries.len(), 1);
    }

    #[test]
    fn test_refresh_entries_preserves_selection() {
        let entries = vec![
            RepoEntry { name: "a.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
            RepoEntry { name: "b.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
            RepoEntry { name: "c.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
        ];
        let mut app = App::new(entries, PathBuf::new(), vec![], vec![], ProjectConfig::default());
        app.table_state.select(Some(1));

        let new_entries = vec![
            RepoEntry { name: "a.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
            RepoEntry { name: "b.txt".to_string(), is_dir: false, last_commit_message: "updated".to_string(), last_commit_date: 0 },
            RepoEntry { name: "c.txt".to_string(), is_dir: false, last_commit_message: "msg".to_string(), last_commit_date: 0 },
        ];
        app.refresh_entries(new_entries);
        assert_eq!(app.table_state.selected(), Some(1));
    }

    #[test]
    fn test_refresh_issues_clamps_selection() {
        let dir = tempfile::tempdir().unwrap();
        let issues = vec![
            Issue { title: "A".to_string(), path: dir.path().join("a.md"), metadata: std::collections::HashMap::new() },
            Issue { title: "B".to_string(), path: dir.path().join("b.md"), metadata: std::collections::HashMap::new() },
        ];
        let mut app = App::new(vec![], PathBuf::new(), issues, vec![], ProjectConfig::default());
        app.issues_table_state.select(Some(1));

        // Refresh with fewer issues
        let new_issues = vec![
            Issue { title: "A".to_string(), path: dir.path().join("a.md"), metadata: std::collections::HashMap::new() },
        ];
        app.refresh_issues(new_issues);
        assert_eq!(app.issues_table_state.selected(), Some(0));
    }

    #[test]
    fn test_project_name_from_config() {
        let config = ProjectConfig {
            name: Some("my-project".to_string()),
            ..ProjectConfig::default()
        };
        let app = App::new(vec![], PathBuf::from("/tmp/something"), vec![], vec![], config);
        assert_eq!(app.project_name(), "my-project");
    }

    #[test]
    fn test_project_name_falls_back_to_folder() {
        let config = ProjectConfig::default(); // name is None
        let app = App::new(vec![], PathBuf::from("/home/user/my-repo"), vec![], vec![], config);
        assert_eq!(app.project_name(), "my-repo");
    }

    #[test]
    fn test_refresh_commits_clamps_selection() {
        let commits = vec![
            crate::history::CommitEntry {
                oid: "abc".to_string(), short_id: "abc".to_string(), summary: "first".to_string(),
                author: "me".to_string(), timestamp: 0, refs: vec![], parent_oids: vec![], graph_line: String::new(),
            },
        ];
        let mut app = App::new(vec![], PathBuf::new(), vec![], commits, ProjectConfig::default());
        app.history_table_state.select(Some(0));

        // Refresh with empty
        app.refresh_commits(vec![]);
        assert_eq!(app.history_table_state.selected(), None);
    }
}
