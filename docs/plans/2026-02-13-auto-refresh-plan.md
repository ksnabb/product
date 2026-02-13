# Auto-refresh Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Auto-refresh TUI views when filesystem or git repository changes are detected.

**Architecture:** A new `src/watcher.rs` module spawns a background thread using the `notify` crate to watch the repo directory. Filesystem events are classified by path, debounced for 500ms, and sent as `RefreshSignal` variants over `std::sync::mpsc`. The main event loop checks for signals via non-blocking `try_recv()` and reloads data accordingly.

**Tech Stack:** `notify = "7"` (filesystem watcher), `std::sync::mpsc` (channel), `std::thread` (background thread)

---

### Task 1: Add `notify` dependency

**Files:**
- Modify: `Cargo.toml`

**Step 1: Add notify to dependencies**

In `Cargo.toml`, add `notify = "7"` to `[dependencies]`:

```toml
[dependencies]
ratatui = "0.29"
clap = { version = "4", features = ["derive"] }
color-eyre = "0.6"
git2 = "0.20"
toml = "0.8"
serde = { version = "1", features = ["derive"] }
notify = "7"
```

**Step 2: Verify it compiles**

Run: `cargo build`
Expected: Compiles successfully (notify and its transitive deps download and build)

**Step 3: Commit**

```bash
git add Cargo.toml Cargo.lock
git commit -m "deps: add notify crate for filesystem watching"
```

---

### Task 2: Create `RefreshSignal` enum and event classification function

**Files:**
- Create: `src/watcher.rs`
- Modify: `src/main.rs` (add `mod watcher;`)

**Step 1: Write failing tests for event classification**

Create `src/watcher.rs` with the `RefreshSignal` enum and tests for a `classify_path` function:

```rust
use std::path::Path;

/// Signals which tab's data needs reloading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshSignal {
    Files,
    Issues,
    History,
}

/// Classify a changed path into the refresh signals it should trigger.
/// Returns an empty vec for paths that should be ignored.
fn classify_path(path: &Path, repo_path: &Path) -> Vec<RefreshSignal> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo() -> PathBuf {
        PathBuf::from("/repo")
    }

    #[test]
    fn test_issue_file_triggers_issues_signal() {
        let signals = classify_path(
            Path::new("/repo/.product/issues/bug.md"),
            &repo(),
        );
        assert_eq!(signals, vec![RefreshSignal::Issues]);
    }

    #[test]
    fn test_git_refs_triggers_history_and_files() {
        let signals = classify_path(
            Path::new("/repo/.git/refs/heads/main"),
            &repo(),
        );
        assert!(signals.contains(&RefreshSignal::History));
        assert!(signals.contains(&RefreshSignal::Files));
    }

    #[test]
    fn test_git_head_triggers_history_and_files() {
        let signals = classify_path(
            Path::new("/repo/.git/HEAD"),
            &repo(),
        );
        assert!(signals.contains(&RefreshSignal::History));
        assert!(signals.contains(&RefreshSignal::Files));
    }

    #[test]
    fn test_regular_file_triggers_files() {
        let signals = classify_path(
            Path::new("/repo/src/main.rs"),
            &repo(),
        );
        assert_eq!(signals, vec![RefreshSignal::Files]);
    }

    #[test]
    fn test_git_objects_ignored() {
        let signals = classify_path(
            Path::new("/repo/.git/objects/ab/cdef1234"),
            &repo(),
        );
        assert!(signals.is_empty());
    }

    #[test]
    fn test_git_index_lock_ignored() {
        let signals = classify_path(
            Path::new("/repo/.git/index.lock"),
            &repo(),
        );
        assert!(signals.is_empty());
    }
}
```

**Step 2: Register the module**

In `src/main.rs`, add `mod watcher;` after the existing module declarations (line 6):

```rust
mod config;
mod git;
mod history;
mod init;
mod issues;
mod ui;
mod watcher;
```

**Step 3: Run tests to verify they fail**

Run: `cargo test watcher`
Expected: FAIL — `classify_path` has `todo!()`

**Step 4: Implement `classify_path`**

Replace the `todo!()` in `classify_path`:

```rust
fn classify_path(path: &Path, repo_path: &Path) -> Vec<RefreshSignal> {
    let Ok(relative) = path.strip_prefix(repo_path) else {
        return vec![];
    };

    let rel_str = relative.to_string_lossy();

    // .product/issues/ changes → Issues
    if rel_str.starts_with(".product/issues") {
        return vec![RefreshSignal::Issues];
    }

    // .git/refs/ or .git/HEAD → History + Files (branch switch, new commit)
    if rel_str.starts_with(".git/refs") || rel_str == ".git/HEAD" {
        return vec![RefreshSignal::History, RefreshSignal::Files];
    }

    // Other .git internals (objects, index.lock, etc.) → ignored
    if rel_str.starts_with(".git") {
        return vec![];
    }

    // Regular working tree files → Files
    vec![RefreshSignal::Files]
}
```

**Step 5: Run tests to verify they pass**

Run: `cargo test watcher`
Expected: All 6 tests pass

**Step 6: Run clippy**

Run: `cargo clippy`
Expected: No warnings

**Step 7: Commit**

```bash
git add src/watcher.rs src/main.rs
git commit -m "feat: add RefreshSignal enum and path classification with tests"
```

---

### Task 3: Implement the watcher thread spawn function

**Files:**
- Modify: `src/watcher.rs`

**Step 1: Write a test for the public `spawn_watcher` function**

Add a test that verifies `spawn_watcher` returns a receiver and doesn't panic:

```rust
#[test]
fn test_spawn_watcher_returns_receiver() {
    let dir = tempfile::tempdir().unwrap();
    let rx = spawn_watcher(dir.path());
    // Watcher is running — receiver should be valid
    // No events yet, so try_recv should be empty
    assert!(rx.try_recv().is_err());
}
```

Add `use std::sync::mpsc;` at the top of the file.

**Step 2: Run test to verify it fails**

Run: `cargo test test_spawn_watcher`
Expected: FAIL — `spawn_watcher` not defined

**Step 3: Implement `spawn_watcher`**

Add the following to `src/watcher.rs`:

```rust
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use notify::{Watcher, RecursiveMode};

/// Spawn a background thread that watches `repo_path` for filesystem changes.
/// Returns a receiver that yields `RefreshSignal` values when data needs reloading.
/// The watcher thread runs until the receiver is dropped.
pub fn spawn_watcher(repo_path: &Path) -> mpsc::Receiver<RefreshSignal> {
    let (tx, rx) = mpsc::channel();
    let path = repo_path.to_path_buf();

    thread::spawn(move || {
        let (notify_tx, notify_rx) = mpsc::channel();

        let Ok(mut watcher) = notify::recommended_watcher(move |event: Result<notify::Event, notify::Error>| {
            if let Ok(event) = event {
                let _ = notify_tx.send(event);
            }
        }) else {
            return; // If watcher creation fails, thread exits silently
        };

        if watcher.watch(&path, RecursiveMode::Recursive).is_err() {
            return; // If watch setup fails, thread exits silently
        }

        loop {
            // Block until first event arrives
            let Ok(event) = notify_rx.recv() else {
                break; // Channel closed
            };

            let mut needs_files = false;
            let mut needs_issues = false;
            let mut needs_history = false;

            // Classify initial event
            for p in &event.paths {
                for signal in classify_path(p, &path) {
                    match signal {
                        RefreshSignal::Files => needs_files = true,
                        RefreshSignal::Issues => needs_issues = true,
                        RefreshSignal::History => needs_history = true,
                    }
                }
            }

            // Debounce: drain events for 500ms
            while let Ok(event) = notify_rx.recv_timeout(Duration::from_millis(500)) {
                for p in &event.paths {
                    for signal in classify_path(p, &path) {
                        match signal {
                            RefreshSignal::Files => needs_files = true,
                            RefreshSignal::Issues => needs_issues = true,
                            RefreshSignal::History => needs_history = true,
                        }
                    }
                }
            }

            // Send accumulated signals — if send fails, receiver was dropped, so exit
            if needs_files && tx.send(RefreshSignal::Files).is_err() {
                break;
            }
            if needs_issues && tx.send(RefreshSignal::Issues).is_err() {
                break;
            }
            if needs_history && tx.send(RefreshSignal::History).is_err() {
                break;
            }
        }
    });

    rx
}
```

**Step 4: Run tests**

Run: `cargo test watcher`
Expected: All tests pass (including the new `test_spawn_watcher_returns_receiver`)

**Step 5: Run clippy**

Run: `cargo clippy`
Expected: No warnings

**Step 6: Commit**

```bash
git add src/watcher.rs
git commit -m "feat: implement spawn_watcher with debounced filesystem watching"
```

---

### Task 4: Add refresh methods to App

**Files:**
- Modify: `src/ui.rs`

**Step 1: Write tests for refresh methods**

Add tests to `src/ui.rs` `mod tests` block. These test that refreshing data preserves/clamps selection:

```rust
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
```

**Step 2: Run tests to verify they fail**

Run: `cargo test refresh`
Expected: FAIL — methods not defined

**Step 3: Implement refresh methods on App**

Add these methods to the `impl App` block in `src/ui.rs`:

```rust
/// Replace entries, clamping selection to new length.
pub fn refresh_entries(&mut self, entries: Vec<RepoEntry>) {
    let selected = self.table_state.selected();
    self.entries = entries;
    if self.entries.is_empty() {
        self.table_state.select(None);
    } else if let Some(i) = selected {
        if i >= self.entries.len() {
            self.table_state.select(Some(self.entries.len() - 1));
        }
    }
}

/// Replace issues, clamping selection to new length.
pub fn refresh_issues(&mut self, issues: Vec<Issue>) {
    let selected = self.issues_table_state.selected();
    self.issues = issues;
    if self.issues.is_empty() {
        self.issues_table_state.select(None);
    } else if let Some(i) = selected {
        if i >= self.issues.len() {
            self.issues_table_state.select(Some(self.issues.len() - 1));
        }
    }
}

/// Replace commits, clamping selection to new length.
pub fn refresh_commits(&mut self, commits: Vec<crate::history::CommitEntry>) {
    let selected = self.history_table_state.selected();
    self.commits = commits;
    if self.commits.is_empty() {
        self.history_table_state.select(None);
    } else if let Some(i) = selected {
        if i >= self.commits.len() {
            self.history_table_state.select(Some(self.commits.len() - 1));
        }
    }
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test refresh`
Expected: All 4 refresh tests pass

**Step 5: Run clippy**

Run: `cargo clippy`
Expected: No warnings

**Step 6: Commit**

```bash
git add src/ui.rs
git commit -m "feat: add refresh methods with selection clamping to App"
```

---

### Task 5: Integrate watcher into main event loop

**Files:**
- Modify: `src/main.rs`

**Step 1: Wire up the watcher in `run_tui`**

In `src/main.rs`, modify the `run` function signature to accept a receiver, and modify `run_tui` to spawn the watcher and pass the receiver. Update `run` to check for refresh signals.

Replace the `run_tui` function (lines 55-78) with:

```rust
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
```

Replace the `run` function signature and add refresh handling at the top of the loop (lines 81-214):

```rust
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
            // ... existing key handling unchanged ...
```

The key handling block inside the `if` stays exactly as-is (lines 90-207).

**Step 2: Verify it compiles**

Run: `cargo build`
Expected: Compiles successfully

**Step 3: Run all tests**

Run: `cargo test`
Expected: All tests pass

**Step 4: Run clippy**

Run: `cargo clippy`
Expected: No warnings

**Step 5: Commit**

```bash
git add src/main.rs
git commit -m "feat: integrate filesystem watcher into main event loop"
```

---

### Task 6: Manual smoke test

This task verifies the end-to-end behavior works correctly.

**Step 1: Run the TUI against this repo**

Run: `cargo run`

**Step 2: Test Files tab refresh**

In another terminal, create a new file in the repo:
```bash
touch /Users/ksnabb/development/geonition/product/test-refresh.txt
git add test-refresh.txt && git commit -m "test"
```

Verify the Files tab updates to show the new file within ~1 second.

**Step 3: Test Issues tab refresh**

In another terminal, create a new issue:
```bash
echo -e "---\nstatus: triage\n---\n# Test auto-refresh" > .product/issues/test-refresh.md
```

Verify the Issues tab updates to show the new issue.

**Step 4: Test History tab refresh**

Make a commit and verify the History tab updates.

**Step 5: Clean up test files**

```bash
rm -f test-refresh.txt .product/issues/test-refresh.md
```

**Step 6: Commit (nothing to commit — this was manual testing)**

No code changes. Proceed to next task.

---

### Task 7: Final cleanup and full test pass

**Step 1: Run full test suite**

Run: `cargo test`
Expected: All tests pass

**Step 2: Run clippy**

Run: `cargo clippy`
Expected: No warnings

**Step 3: Final commit if any cleanup was needed**

Only commit if changes were made during cleanup.
