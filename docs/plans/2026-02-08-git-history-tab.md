# Git History Tab Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add a "History" tab to the TUI that displays the git commit log as a navigable tree/graph with branch decorations, and a commit detail view showing the full message and diff stat.

**Architecture:** New `src/history.rs` module handles commit data loading and graph layout computation. The `Tab` enum in `src/ui.rs` gains a `History` variant. Commits are loaded via `git2::Revwalk` with topological+time sorting, pushing all refs. Graph drawing tracks "active columns" to render `*`, `|`, `\`, `/` characters. Detail view uses `diff_tree_to_tree` + `diff.stats()` for file change summaries.

**Tech Stack:** Rust (edition 2024), git2 0.20 (Revwalk, References, Diff), ratatui 0.29 (Table, Paragraph, Spans), color-eyre 0.6

---

### Task 1: Add `CommitEntry` struct and `get_commits()` function with tests

**Files:**
- Create: `src/history.rs`
- Modify: `src/main.rs:1-3` (add `mod history;`)

**Step 1: Create `src/history.rs` with `CommitEntry` struct and stub**

```rust
use std::collections::HashMap;
use std::path::Path;

use color_eyre::eyre::WrapErr;
use git2::Repository;

/// One commit for display in the history tab.
#[derive(Debug, Clone)]
pub struct CommitEntry {
    pub oid: String,         // full hex OID
    pub short_id: String,    // first 7 chars
    pub summary: String,     // first line of commit message
    pub author: String,
    pub timestamp: i64,
    pub refs: Vec<String>,   // branch/tag names pointing at this commit
    pub parent_oids: Vec<String>,
}

/// Maximum number of commits to load (keeps large repos fast).
const MAX_COMMITS: usize = 500;
```

**Step 2: Write the failing test for `get_commits()`**

Add to the bottom of `src/history.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use git2::Repository as GitRepo;

    fn create_test_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let repo = GitRepo::init(dir.path()).expect("failed to init repo");
        let mut config = repo.config().expect("failed to get config");
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();
        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
        let mut index = repo.index().unwrap();
        for (path, content) in files {
            let full_path = dir.path().join(path);
            if let Some(parent) = full_path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&full_path, content).unwrap();
            index.add_path(std::path::Path::new(path)).unwrap();
        }
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[]).unwrap();
        dir
    }

    fn add_commit(repo_path: &std::path::Path, files: &[(&str, &str)], message: &str) {
        let repo = GitRepo::open(repo_path).unwrap();
        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
        let mut index = repo.index().unwrap();
        for (path, content) in files {
            let full_path = repo_path.join(path);
            if let Some(parent) = full_path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&full_path, content).unwrap();
            index.add_path(std::path::Path::new(path)).unwrap();
        }
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &[&head]).unwrap();
    }

    #[test]
    fn test_get_commits_single_commit() {
        let dir = create_test_repo(&[("file.txt", "hello")]);
        let commits = get_commits(dir.path()).unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].summary, "Initial commit");
        assert_eq!(commits[0].short_id.len(), 7);
        assert_eq!(commits[0].author, "Test User");
        assert!(commits[0].parent_oids.is_empty());
    }

    #[test]
    fn test_get_commits_multiple_commits() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        add_commit(dir.path(), &[("file.txt", "v2")], "Second commit");
        add_commit(dir.path(), &[("file.txt", "v3")], "Third commit");
        let commits = get_commits(dir.path()).unwrap();
        assert_eq!(commits.len(), 3);
        // Most recent first (topological + time)
        assert_eq!(commits[0].summary, "Third commit");
        assert_eq!(commits[1].summary, "Second commit");
        assert_eq!(commits[2].summary, "Initial commit");
        // Each has one parent except the first commit (which is last in the list)
        assert_eq!(commits[0].parent_oids.len(), 1);
        assert_eq!(commits[2].parent_oids.len(), 0);
    }

    #[test]
    fn test_get_commits_empty_repo() {
        let dir = tempfile::tempdir().unwrap();
        let _repo = GitRepo::init(dir.path()).unwrap();
        let commits = get_commits(dir.path()).unwrap();
        assert!(commits.is_empty());
    }

    #[test]
    fn test_get_commits_includes_branch_refs() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        // HEAD is on "main" (or "master") — the tip commit should have a ref
        let commits = get_commits(dir.path()).unwrap();
        assert!(!commits[0].refs.is_empty());
    }
}
```

**Step 3: Run the tests to verify they fail**

Run: `cargo test --lib history`
Expected: FAIL — `get_commits` function not found

**Step 4: Implement `get_commits()`**

Add between the struct definitions and the test module in `src/history.rs`:

```rust
/// Load commit history from all refs, sorted topologically then by time.
/// Returns up to MAX_COMMITS entries.
pub fn get_commits(path: &Path) -> color_eyre::Result<Vec<CommitEntry>> {
    let repo = Repository::discover(path)
        .wrap_err_with(|| format!("failed to open git repository at {}", path.display()))?;

    // If there's no HEAD (empty repo), return empty
    if repo.head().is_err() {
        return Ok(vec![]);
    }

    // Map OID -> list of ref names for decoration
    let ref_map = build_ref_map(&repo)?;

    let mut revwalk = repo.revwalk()?;
    revwalk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)?;
    // Push all refs so we get all branches and tags
    revwalk.push_glob("refs/*")?;

    let mut commits = Vec::new();
    for oid in revwalk {
        if commits.len() >= MAX_COMMITS {
            break;
        }
        let oid = oid?;
        let commit = repo.find_commit(oid)?;
        let hex = oid.to_string();
        let short = hex[..7].to_string();
        let summary = commit.summary().unwrap_or("").to_string();
        let author = commit.author().name().unwrap_or("").to_string();
        let timestamp = commit.time().seconds();
        let refs = ref_map.get(&hex).cloned().unwrap_or_default();
        let parent_oids = (0..commit.parent_count())
            .map(|i| commit.parent_id(i).to_string())
            .collect();

        commits.push(CommitEntry {
            oid: hex,
            short_id: short,
            summary,
            author,
            timestamp,
            refs,
            parent_oids,
        });
    }

    Ok(commits)
}

/// Build a mapping from commit OID hex string to branch/tag names.
fn build_ref_map(repo: &Repository) -> color_eyre::Result<HashMap<String, Vec<String>>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();

    for reference in repo.references()? {
        let reference = reference?;
        let name = match reference.shorthand() {
            Some(n) => n.to_string(),
            None => continue,
        };
        // Skip HEAD — we only want branch/tag names
        if name == "HEAD" {
            continue;
        }
        if let Some(oid) = reference.target() {
            map.entry(oid.to_string()).or_default().push(name);
        } else if let Ok(resolved) = reference.resolve() {
            if let Some(oid) = resolved.target() {
                map.entry(oid.to_string()).or_default().push(name);
            }
        }
    }

    Ok(map)
}
```

**Step 5: Add `mod history;` to `src/main.rs`**

Add `mod history;` after `mod issues;` on line 2 of `src/main.rs`.

**Step 6: Run the tests to verify they pass**

Run: `cargo test --lib history`
Expected: All 4 tests PASS

**Step 7: Commit**

```bash
git add src/history.rs src/main.rs
git commit -m "feat(history): add CommitEntry struct and get_commits() with tests"
```

---

### Task 2: Add graph layout computation with tests

**Files:**
- Modify: `src/history.rs`

This task adds the text-based graph column computation. Each commit gets a `graph_line: String` showing its position in the branch/merge graph (e.g., `* `, `| * `, `| |/`).

**Step 1: Write the failing test for `compute_graph()`**

Add to the test module in `src/history.rs`:

```rust
    #[test]
    fn test_compute_graph_linear() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        add_commit(dir.path(), &[("file.txt", "v2")], "Second");
        let mut commits = get_commits(dir.path()).unwrap();
        compute_graph(&mut commits);
        // Linear history: each commit is just "* "
        assert_eq!(commits[0].graph_line, "* ");
        assert_eq!(commits[1].graph_line, "* ");
    }

    #[test]
    fn test_compute_graph_merge() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        let repo = GitRepo::open(dir.path()).unwrap();
        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();

        // Create a branch from initial commit
        let head_commit = repo.head().unwrap().peel_to_commit().unwrap();
        repo.branch("feature", &head_commit, false).unwrap();

        // Add commit on main
        add_commit(dir.path(), &[("main.txt", "main work")], "Main work");

        // Add commit on feature
        {
            let repo = GitRepo::open(dir.path()).unwrap();
            let feature_commit = repo.find_branch("feature", git2::BranchType::Local)
                .unwrap().get().peel_to_commit().unwrap();
            repo.set_head_detached(feature_commit.id()).unwrap();

            let mut index = repo.index().unwrap();
            std::fs::write(dir.path().join("feature.txt"), "feature work").unwrap();
            index.add_path(std::path::Path::new("feature.txt")).unwrap();
            index.write().unwrap();
            let tree_oid = index.write_tree().unwrap();
            let tree = repo.find_tree(tree_oid).unwrap();
            repo.commit(Some("HEAD"), &sig, &sig, "Feature work", &tree, &[&feature_commit]).unwrap();
        }

        // Merge feature into main
        {
            let repo = GitRepo::open(dir.path()).unwrap();
            let main_branch = repo.find_branch("main", git2::BranchType::Local)
                .unwrap_or_else(|_| repo.find_branch("master", git2::BranchType::Local).unwrap());
            let main_commit = main_branch.get().peel_to_commit().unwrap();
            let feature_tip = repo.head().unwrap().peel_to_commit().unwrap();

            repo.checkout_tree(main_commit.tree().unwrap().as_object(), None).unwrap();
            repo.set_head(&format!("refs/heads/{}", main_branch.name().unwrap().unwrap())).unwrap();

            let mut index = repo.merge_commits(&main_commit, &feature_tip, None).unwrap();
            let tree_oid = index.write_tree_to(&repo).unwrap();
            let tree = repo.find_tree(tree_oid).unwrap();
            repo.commit(
                Some("HEAD"), &sig, &sig, "Merge feature",
                &tree, &[&main_commit, &feature_tip],
            ).unwrap();
        }

        let mut commits = get_commits(dir.path()).unwrap();
        compute_graph(&mut commits);
        // Merge commit should have 2 parents
        assert_eq!(commits[0].parent_oids.len(), 2);
        // Graph lines should be non-empty strings
        for c in &commits {
            assert!(!c.graph_line.is_empty());
        }
    }
```

**Step 2: Run tests to verify they fail**

Run: `cargo test --lib history::tests::test_compute_graph`
Expected: FAIL — `graph_line` field not found, `compute_graph` not found

**Step 3: Add `graph_line` field to `CommitEntry` and implement `compute_graph()`**

Add `pub graph_line: String,` field to `CommitEntry`. Initialize it as `String::new()` in `get_commits()`.

Then add the `compute_graph()` function:

```rust
/// Computes the text-based graph column for each commit.
/// Mutates each commit's `graph_line` field in place.
///
/// Tracks "active columns" — each column holds the OID of the commit it's
/// waiting to see next (i.e., the parent). When a commit appears, it occupies
/// its column and replaces the tracked OID with its own parent(s).
pub fn compute_graph(commits: &mut [CommitEntry]) {
    // Each active column tracks the OID it's expecting next
    let mut columns: Vec<String> = Vec::new();

    for commit in commits.iter_mut() {
        // Find which column(s) this commit occupies
        let positions: Vec<usize> = columns
            .iter()
            .enumerate()
            .filter(|(_, oid)| *oid == &commit.oid)
            .map(|(i, _)| i)
            .collect();

        let col = if positions.is_empty() {
            // New branch: add a new column
            columns.push(commit.oid.clone());
            columns.len() - 1
        } else {
            positions[0]
        };

        // Build the graph line
        let mut line = String::new();
        for (i, _) in columns.iter().enumerate() {
            if i == col {
                line.push('*');
            } else {
                line.push('|');
            }
            line.push(' ');
        }

        // Handle merge: if this commit appears in multiple columns, collapse extras
        if positions.len() > 1 {
            for &pos in positions.iter().skip(1).rev() {
                columns.remove(pos);
            }
        }

        // Replace current column with first parent, add extra columns for additional parents
        if commit.parent_oids.is_empty() {
            // Root commit — remove the column
            columns.remove(col);
        } else {
            columns[col] = commit.parent_oids[0].clone();
            // Additional parents get new columns
            for parent_oid in commit.parent_oids.iter().skip(1) {
                // Only add if not already tracked
                if !columns.contains(parent_oid) {
                    columns.insert(col + 1, parent_oid.clone());
                }
            }
        }

        commit.graph_line = line;
    }
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test --lib history`
Expected: All tests PASS

**Step 5: Commit**

```bash
git add src/history.rs
git commit -m "feat(history): add graph layout computation for commit tree"
```

---

### Task 3: Add `get_commit_detail()` for the detail view with tests

**Files:**
- Modify: `src/history.rs`

**Step 1: Write the failing test**

Add to the test module in `src/history.rs`:

```rust
    #[test]
    fn test_get_commit_detail() {
        let dir = create_test_repo(&[("file.txt", "hello")]);
        let commits = get_commits(dir.path()).unwrap();
        let detail = get_commit_detail(dir.path(), &commits[0].oid).unwrap();
        assert!(detail.contains("Initial commit"));
        assert!(detail.contains("Test User"));
        assert!(detail.contains("file.txt"));
    }
```

**Step 2: Run test to verify it fails**

Run: `cargo test --lib history::tests::test_get_commit_detail`
Expected: FAIL — `get_commit_detail` not found

**Step 3: Implement `get_commit_detail()`**

```rust
/// Returns a formatted string with the full commit details and diff stat.
pub fn get_commit_detail(path: &Path, oid_hex: &str) -> color_eyre::Result<String> {
    let repo = Repository::discover(path)?;
    let oid = git2::Oid::from_str(oid_hex)?;
    let commit = repo.find_commit(oid)?;

    let mut out = String::new();

    // Header
    out.push_str(&format!("commit {}\n", &oid_hex[..7]));
    out.push_str(&format!(
        "Author: {} <{}>\n",
        commit.author().name().unwrap_or(""),
        commit.author().email().unwrap_or("")
    ));
    out.push_str(&format!(
        "Date:   {}\n",
        crate::git::format_relative_time(commit.time().seconds())
    ));
    out.push('\n');

    // Full message
    let message = commit.message().unwrap_or("");
    for line in message.lines() {
        out.push_str(&format!("    {line}\n"));
    }
    out.push('\n');

    // Diff stat
    let commit_tree = commit.tree()?;
    let parent_tree = if commit.parent_count() > 0 {
        Some(commit.parent(0)?.tree()?)
    } else {
        None
    };
    let diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&commit_tree), None)?;
    let stats = diff.stats()?;

    out.push_str(&format!(
        " {} file{} changed",
        stats.files_changed(),
        if stats.files_changed() == 1 { "" } else { "s" }
    ));
    if stats.insertions() > 0 {
        out.push_str(&format!(", {} insertion{}", stats.insertions(), if stats.insertions() == 1 { "" } else { "s" }));
    }
    if stats.deletions() > 0 {
        out.push_str(&format!(", {} deletion{}", stats.deletions(), if stats.deletions() == 1 { "" } else { "s" }));
    }
    out.push('\n');
    out.push('\n');

    // Per-file changes
    for delta in diff.deltas() {
        let path_str = delta.new_file().path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(unknown)".to_string());
        let status = match delta.status() {
            git2::Delta::Added => "A",
            git2::Delta::Deleted => "D",
            git2::Delta::Modified => "M",
            git2::Delta::Renamed => "R",
            _ => "?",
        };
        out.push_str(&format!("  {status}  {path_str}\n"));
    }

    Ok(out)
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test --lib history`
Expected: All tests PASS

**Step 5: Commit**

```bash
git add src/history.rs
git commit -m "feat(history): add get_commit_detail() for commit detail view"
```

---

### Task 4: Add `History` variant to `Tab` enum and wire up App state

**Files:**
- Modify: `src/ui.rs` (Tab enum, App struct, switch_tab, render)
- Modify: `src/main.rs` (load history data, pass to App, add key handling)

**Step 1: Write the failing test for tab switching**

Add to the test module in `src/ui.rs`:

```rust
    #[test]
    fn test_switch_tab_includes_history() {
        let mut app = App::new(vec![], PathBuf::new(), vec![], vec![]);
        assert!(matches!(app.current_tab, Tab::Files));
        app.switch_tab();
        assert!(matches!(app.current_tab, Tab::Issues));
        app.switch_tab();
        assert!(matches!(app.current_tab, Tab::History));
        app.switch_tab();
        assert!(matches!(app.current_tab, Tab::Files));
    }
```

**Step 2: Run test to verify it fails**

Run: `cargo test --lib ui::tests::test_switch_tab_includes_history`
Expected: FAIL — `Tab::History` not found, `App::new` signature mismatch

**Step 3: Update `Tab` enum, `App` struct, and `App::new()`**

In `src/ui.rs`:

- Add `History` to the `Tab` enum
- Add fields to `App`: `pub commits: Vec<crate::history::CommitEntry>`, `pub history_table_state: TableState`, `pub viewing_commit: Option<String>`, `pub commit_scroll: u16`
- Update `App::new()` to accept `commits: Vec<crate::history::CommitEntry>` as 4th parameter
- Update `switch_tab()` to cycle Files → Issues → History → Files
- Update all existing `App::new()` calls in tests to pass `vec![]` for commits

**Step 4: Update `src/main.rs`**

- After loading issues, load commits: `let mut commits = history::get_commits(&path).unwrap_or_default();` and `history::compute_graph(&mut commits);`
- Pass `commits` to `App::new(entries, path, issues, commits)`
- Add key handling for `Tab::History` in the event loop (same pattern as Issues: Up/Down for list, Right/Enter for detail, Left/Esc to close detail, PageUp/PageDown for scrolling)

**Step 5: Run all tests to verify they pass**

Run: `cargo test`
Expected: All tests PASS (existing tests updated with new `App::new` signature)

**Step 6: Commit**

```bash
git add src/ui.rs src/main.rs
git commit -m "feat(history): add History tab variant and wire up App state"
```

---

### Task 5: Render the history list view

**Files:**
- Modify: `src/ui.rs` (add `render_history_list`, update `render()`, update status bar)

**Step 1: Add `render_history_list()` function and wire it into `render()`**

In `src/ui.rs`, add a new `render_history_list()` function following the same pattern as `render_files()` and `render_issues_list()`:

```rust
fn render_history_list(frame: &mut Frame, app: &mut App, area: ratatui::layout::Rect) {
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
```

Update the `render()` function's tab match to include:
```rust
Tab::History => {
    if app.viewing_commit.is_some() {
        render_commit_detail(frame, app, chunks[1]);
    } else {
        render_history_list(frame, app, chunks[1]);
    }
}
```

Update the tab titles: `vec![Line::from("Files"), Line::from("Issues"), Line::from("History")]`

Update `selected_tab` match to include `Tab::History => 2`.

Update the status bar to include `Tab::History` cases.

Handle the empty state: if `app.commits.is_empty()`, render a Paragraph with "No commits" instead of the table.

**Step 2: Run `cargo build` to verify it compiles**

Run: `cargo build`
Expected: SUCCESS

**Step 3: Commit**

```bash
git add src/ui.rs
git commit -m "feat(history): render history list view with graph column"
```

---

### Task 6: Render the commit detail view and wire up navigation

**Files:**
- Modify: `src/ui.rs` (add `render_commit_detail`, add `open_commit`/`close_commit` to App)
- Modify: `src/main.rs` (add key handling for History tab detail)

**Step 1: Add `open_commit()` and `close_commit()` to App**

```rust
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
```

**Step 2: Add `render_commit_detail()`**

```rust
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
```

**Step 3: Wire up key handling in `src/main.rs`**

In the event loop, add `Tab::History` arms to the existing key handling matches — same pattern as `Tab::Issues`:

- `Esc` with `viewing_commit.is_some()` → `close_commit()`
- `Up` with `viewing_commit.is_some()` → decrement `commit_scroll`
- `Up` without → `history_table_state.select_previous()`
- `Down` with → increment `commit_scroll`
- `Down` without → `history_table_state.select_next()`
- `Right/Enter` without `viewing_commit` → `app.open_commit()`
- `Left` with `viewing_commit` → `close_commit()`
- `PageUp/PageDown` with `viewing_commit` → page scroll

**Step 4: Run all tests**

Run: `cargo test`
Expected: All tests PASS

**Step 5: Run `cargo clippy`**

Run: `cargo clippy`
Expected: No warnings

**Step 6: Commit**

```bash
git add src/ui.rs src/main.rs
git commit -m "feat(history): add commit detail view and navigation"
```

---

### Task 7: Manual testing and polish

**Files:**
- No new files — run the app and verify behavior

**Step 1: Run the app against this repository**

Run: `cargo run`

Verify:
- Tab key cycles: Files → Issues → History → Files
- History tab shows commits with graph, hash, message, author, date
- Branch names appear next to their tip commits
- Up/Down navigates the commit list
- Right/Enter opens commit detail with full message and diff stat
- Left/Esc returns to the list
- PageUp/PageDown scrolls the detail view
- Empty repo shows "No commits" (test with `cargo run -- /tmp/empty-repo` after creating one)

**Step 2: Run final checks**

Run: `cargo test && cargo clippy`
Expected: All pass, no warnings

**Step 3: Final commit if any polish needed**

```bash
git add -A
git commit -m "chore(history): polish and cleanup"
```
