# Issues Tab Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add an Issues tab for browsing markdown issue files from `.projects/issues/`.

**Architecture:** New `src/issues.rs` module for filesystem I/O, `Tab` enum in `App` for view switching, conditional rendering in `ui.rs`. Issues loaded at startup, tab switching via Tab key, issue detail via right arrow.

**Tech Stack:** Rust (edition 2024), ratatui 0.29, color-eyre 0.6, tempfile 3 (dev)

---

### Task 1: Create `src/issues.rs` with `Issue` struct and `get_issues()`

**Files:**
- Create: `src/issues.rs`

**Step 1: Write the failing tests**

Create `src/issues.rs` with the struct, function stubs, and tests:

```rust
use std::path::{Path, PathBuf};

/// Represents one issue loaded from a markdown file.
pub struct Issue {
    pub title: String,
    pub path: PathBuf,
}

/// Reads `.md` files from `<base>/.projects/issues/`, extracting the first line as title.
/// Returns issues sorted alphabetically by filename. Returns empty vec if directory doesn't exist.
pub fn get_issues(base: &Path) -> Vec<Issue> {
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_issues_dir(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let issues_dir = dir.path().join(".projects").join("issues");
        std::fs::create_dir_all(&issues_dir).unwrap();
        for (name, content) in files {
            std::fs::write(issues_dir.join(name), content).unwrap();
        }
        dir
    }

    #[test]
    fn test_get_issues_reads_from_directory() {
        let dir = create_issues_dir(&[
            ("bug-login.md", "# Login fails on Safari\nDetails here."),
            ("feat-dark-mode.md", "# Add dark mode\nUsers want dark mode."),
        ]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 2);
        let titles: Vec<&str> = issues.iter().map(|i| i.title.as_str()).collect();
        assert!(titles.contains(&"# Login fails on Safari"));
        assert!(titles.contains(&"# Add dark mode"));
    }

    #[test]
    fn test_get_issues_empty_directory() {
        let dir = create_issues_dir(&[]);
        let issues = get_issues(dir.path());
        assert!(issues.is_empty());
    }

    #[test]
    fn test_get_issues_no_directory() {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let issues = get_issues(dir.path());
        assert!(issues.is_empty());
    }

    #[test]
    fn test_get_issues_sorted_by_filename() {
        let dir = create_issues_dir(&[
            ("c-third.md", "Third issue"),
            ("a-first.md", "First issue"),
            ("b-second.md", "Second issue"),
        ]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 3);
        assert_eq!(issues[0].title, "First issue");
        assert_eq!(issues[1].title, "Second issue");
        assert_eq!(issues[2].title, "Third issue");
    }

    #[test]
    fn test_get_issues_ignores_non_md_files() {
        let dir = create_issues_dir(&[
            ("real-issue.md", "A real issue"),
            ("notes.txt", "Not an issue"),
            ("data.json", "{\"nope\": true}"),
        ]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].title, "A real issue");
    }
}
```

**Step 2: Register the module in `main.rs`**

Add `mod issues;` to `src/main.rs` (line 2, after `mod git;`):

```rust
mod git;
mod issues;
mod ui;
```

**Step 3: Run tests to verify they fail**

Run: `cargo test --lib issues`
Expected: 4 tests fail (stub returns empty vec)

**Step 4: Implement `get_issues()`**

Replace the stub in `src/issues.rs`:

```rust
pub fn get_issues(base: &Path) -> Vec<Issue> {
    let issues_dir = base.join(".projects").join("issues");
    let Ok(entries) = std::fs::read_dir(&issues_dir) else {
        return vec![];
    };

    let mut issues: Vec<(String, Issue)> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.ends_with(".md") {
                return None;
            }
            let content = std::fs::read_to_string(entry.path()).ok()?;
            let title = content.lines().next().unwrap_or("(untitled)").to_string();
            Some((file_name, Issue { title, path: entry.path() }))
        })
        .collect();

    issues.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    issues.into_iter().map(|(_, issue)| issue).collect()
}
```

**Step 5: Run tests to verify they pass**

Run: `cargo test --lib issues`
Expected: All 5 tests pass

**Step 6: Commit**

```bash
git add src/issues.rs src/main.rs
git commit -m "feat: add issues module with get_issues()"
```

---

### Task 2: Add `get_issue_content()` to `src/issues.rs`

**Files:**
- Modify: `src/issues.rs`

**Step 1: Write the failing test**

Add to the `tests` module in `src/issues.rs`:

```rust
    #[test]
    fn test_get_issue_content() {
        let dir = create_issues_dir(&[
            ("my-issue.md", "# Title\n\nFull description of the issue.\nMore details."),
        ]);
        let issues = get_issues(dir.path());
        let content = get_issue_content(&issues[0].path).expect("should read content");
        assert_eq!(content, "# Title\n\nFull description of the issue.\nMore details.");
    }
```

**Step 2: Run test to verify it fails**

Run: `cargo test --lib issues::tests::test_get_issue_content`
Expected: FAIL — `get_issue_content` not found

**Step 3: Implement `get_issue_content()`**

Add to `src/issues.rs` after `get_issues()`:

```rust
/// Reads the full content of an issue file.
pub fn get_issue_content(path: &Path) -> color_eyre::Result<String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| color_eyre::eyre::eyre!("failed to read issue at {}: {e}", path.display()))?;
    Ok(content)
}
```

Also add at the top of `src/issues.rs`:

```rust
use color_eyre;
```

**Step 4: Run tests to verify they pass**

Run: `cargo test --lib issues`
Expected: All 6 tests pass

**Step 5: Commit**

```bash
git add src/issues.rs
git commit -m "feat: add get_issue_content()"
```

---

### Task 3: Add `Tab` enum and new fields to `App`

**Files:**
- Modify: `src/ui.rs`

**Step 1: Write the failing tests**

Add to the `tests` module in `src/ui.rs`:

```rust
    use crate::issues::Issue;

    #[test]
    fn test_switch_tab() {
        let app = App::new(vec![], PathBuf::new(), vec![]);
        assert!(matches!(app.current_tab, Tab::Files));

        let mut app = app;
        app.switch_tab();
        assert!(matches!(app.current_tab, Tab::Issues));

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
        }];
        let mut app = App::new(vec![], PathBuf::new(), issues);
        app.current_tab = Tab::Issues;
        assert!(app.viewing_issue.is_none());

        app.open_issue().unwrap();
        assert_eq!(app.viewing_issue.as_deref(), Some("# Test Issue\n\nSome content here."));

        app.close_issue();
        assert!(app.viewing_issue.is_none());
    }
```

**Step 2: Run tests to verify they fail**

Run: `cargo test --lib ui::tests::test_switch_tab`
Expected: FAIL — `Tab` not found, `App::new` signature wrong

**Step 3: Add `Tab` enum, update `App` struct, update `App::new()`**

In `src/ui.rs`, add after the imports:

```rust
use crate::issues::{self, Issue};

pub enum Tab {
    Files,
    Issues,
}
```

Update the `App` struct:

```rust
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
}
```

Update `App::new()`:

```rust
    pub fn new(entries: Vec<RepoEntry>, repo_path: PathBuf, issues: Vec<Issue>) -> Self {
        let mut table_state = TableState::default();
        if !entries.is_empty() {
            table_state.select_first();
        }
        let mut issues_table_state = TableState::default();
        if !issues.is_empty() {
            issues_table_state.select_first();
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
        }
    }
```

Add the new methods:

```rust
    pub fn switch_tab(&mut self) {
        self.current_tab = match self.current_tab {
            Tab::Files => Tab::Issues,
            Tab::Issues => Tab::Files,
        };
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
```

**Step 4: Fix existing tests — update `App::new()` calls**

In `src/ui.rs` tests, update all existing `App::new()` calls to pass the third argument:

- `App::new(vec![], PathBuf::new())` → `App::new(vec![], PathBuf::new(), vec![])`
- `App::new(entries, PathBuf::new())` → `App::new(entries, PathBuf::new(), vec![])`
- `App::new(entries, std::path::PathBuf::new())` → `App::new(entries, std::path::PathBuf::new(), vec![])`

Also update `src/main.rs` where `App::new` is called (line 25):

```rust
    let mut app = App::new(entries, path, vec![]);
```

**Step 5: Run all tests**

Run: `cargo test`
Expected: All tests pass (existing + 2 new)

**Step 6: Commit**

```bash
git add src/ui.rs src/main.rs
git commit -m "feat: add Tab enum and issues state to App"
```

---

### Task 4: Load issues at startup in `main.rs`

**Files:**
- Modify: `src/main.rs`

**Step 1: Update `main()` to load issues**

In `src/main.rs`, add after the git data loading (line 21):

```rust
    let entries = git::get_repo_entries(&path)?;
    let issues = issues::get_issues(&path);
```

And update the `App::new` call:

```rust
    let mut app = App::new(entries, path, issues);
```

**Step 2: Verify it compiles**

Run: `cargo build`
Expected: Compiles without errors

**Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat: load issues at startup"
```

---

### Task 5: Add tab bar and issues list rendering in `ui.rs`

**Files:**
- Modify: `src/ui.rs`

**Step 1: Update the `render()` function**

Replace the entire `render()` function with tab-aware rendering. Add `Tabs` to the ratatui imports:

```rust
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Tabs};
use ratatui::Frame;
```

Replace `render()`:

```rust
pub fn render(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(frame.area());

    // Tab bar
    let tab_titles = vec![Line::from("Files"), Line::from("Issues")];
    let selected_tab = match app.current_tab {
        Tab::Files => 0,
        Tab::Issues => 1,
    };
    let tabs = Tabs::new(tab_titles)
        .select(selected_tab)
        .highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD | Modifier::REVERSED),
        );
    frame.render_widget(tabs, chunks[0]);

    // Main content
    match app.current_tab {
        Tab::Files => render_files(frame, app, chunks[1]),
        Tab::Issues => {
            if app.viewing_issue.is_some() {
                render_issue_detail(frame, app, chunks[1]);
            } else {
                render_issues_list(frame, app, chunks[1]);
            }
        }
    }

    // Status bar
    let status_text = match app.current_tab {
        Tab::Files => "\u{2191}\u{2193}: navigate  \u{2192}: open folder  \u{2190}: back  Tab: issues  Esc: quit",
        Tab::Issues => {
            if app.viewing_issue.is_some() {
                "\u{2191}\u{2193}: scroll  \u{2190}: back  Esc: quit"
            } else {
                "\u{2191}\u{2193}: navigate  \u{2192}: open  Tab: files  Esc: quit"
            }
        }
    };
    let status = Paragraph::new(status_text)
        .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(status, chunks[2]);
}
```

**Step 2: Extract `render_files()` from existing file table code**

Add below `render()`:

```rust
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
```

**Step 3: Add `render_issues_list()`**

```rust
fn render_issues_list(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
    let header = Row::new(vec![Cell::from("Title")])
        .style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .bottom_margin(1);

    let rows: Vec<Row> = app
        .issues
        .iter()
        .map(|issue| Row::new(vec![Cell::from(issue.title.as_str())]))
        .collect();

    let widths = [Constraint::Percentage(100)];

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
```

**Step 4: Add `render_issue_detail()`**

```rust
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
```

**Step 5: Verify it compiles**

Run: `cargo build`
Expected: Compiles without errors

**Step 6: Run all tests**

Run: `cargo test`
Expected: All tests pass

**Step 7: Commit**

```bash
git add src/ui.rs
git commit -m "feat: add tab bar, issues list, and issue detail rendering"
```

---

### Task 6: Update key handling in `main.rs`

**Files:**
- Modify: `src/main.rs`

**Step 1: Update the `run()` event loop**

Replace the key handling match block in `run()`:

```rust
fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> color_eyre::Result<()> {
    loop {
        terminal.draw(|frame| ui::render(frame, app))?;

        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
        {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
                    KeyCode::Tab => {
                        if app.viewing_issue.is_none() {
                            app.switch_tab();
                        }
                    }
                    KeyCode::Up => match (&app.current_tab, &app.viewing_issue) {
                        (Tab::Issues, Some(_)) => {
                            app.issue_scroll = app.issue_scroll.saturating_sub(1);
                        }
                        (Tab::Issues, None) => app.issues_table_state.select_previous(),
                        _ => app.move_up(),
                    },
                    KeyCode::Down => match (&app.current_tab, &app.viewing_issue) {
                        (Tab::Issues, Some(_)) => {
                            app.issue_scroll = app.issue_scroll.saturating_add(1);
                        }
                        (Tab::Issues, None) => app.issues_table_state.select_next(),
                        _ => app.move_down(),
                    },
                    KeyCode::Right => match &app.current_tab {
                        Tab::Issues => {
                            let _ = app.open_issue();
                        }
                        Tab::Files => {
                            let _ = app.navigate_into();
                        }
                    },
                    KeyCode::Left => match (&app.current_tab, &app.viewing_issue) {
                        (Tab::Issues, Some(_)) => app.close_issue(),
                        (Tab::Files, _) => {
                            let _ = app.navigate_up();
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
```

Add the import at the top of `main.rs`:

```rust
use ui::{App, Tab};
```

**Step 2: Verify it compiles**

Run: `cargo build`
Expected: Compiles without errors

**Step 3: Run all tests**

Run: `cargo test`
Expected: All tests pass

**Step 4: Commit**

```bash
git add src/main.rs
git commit -m "feat: add tab-aware key handling for issues navigation"
```

---

### Task 7: Manual smoke test

**Step 1: Create sample issues**

```bash
mkdir -p .projects/issues
echo "# Login page crashes on Safari\n\nWhen using Safari 17, the login page throws a JS error." > .projects/issues/001-login-crash.md
echo "# Add dark mode support\n\nUsers have requested a dark mode toggle in settings." > .projects/issues/002-dark-mode.md
echo "# API response time is slow\n\nThe /users endpoint takes 3+ seconds under load." > .projects/issues/003-slow-api.md
```

**Step 2: Run the app**

Run: `cargo run`

**Step 3: Verify these behaviors**

- App starts on Files tab, tab bar shows `[Files] [Issues]` with Files highlighted
- Press Tab → switches to Issues tab, showing 3 issues by title
- Up/Down arrows navigate the issues list
- Right arrow opens selected issue, showing full markdown content
- Up/Down scrolls the issue content
- Left arrow returns to issues list
- Tab switches back to Files tab
- Esc quits

**Step 4: Commit**

```bash
git add src/
git commit -m "feat: complete issues tab feature"
```

This final commit is only needed if any fixes were made during smoke testing. If everything worked, the feature is complete after Task 6.
