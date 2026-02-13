# Tests & README Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add unit tests for the git data retrieval module and a README explaining how to build and run the program.

**Architecture:** Tests use Rust's built-in `#[cfg(test)]` module convention with inline tests in each source file. The git module tests create temporary git repositories using `git2` + `tempfile` to verify behavior deterministically. The `format_relative_time` function is refactored to accept a "now" parameter, making it testable without system clock dependency.

**Tech Stack:** Rust built-in test framework, `tempfile` crate (dev-dependency), `git2` for test repo creation.

---

### Task 1: Add `tempfile` dev-dependency

**Files:**
- Modify: `Cargo.toml`

**Step 1: Add the dev-dependency**

Add to `Cargo.toml`:

```toml
[dev-dependencies]
tempfile = "3"
```

**Step 2: Verify it compiles**

Run: `cargo check`
Expected: compiles with no errors

**Step 3: Commit**

```bash
git add Cargo.toml Cargo.lock
git commit -m "chore: add tempfile dev-dependency for tests"
```

---

### Task 2: Refactor `format_relative_time` to be testable

The current function calls `SystemTime::now()` internally, making it non-deterministic. Refactor to accept the current timestamp as a parameter, then provide a convenience wrapper.

**Files:**
- Modify: `src/git.rs:119-146`
- Modify: `src/ui.rs:47` (call site)

**Step 1: Write the failing tests for relative time formatting**

Add to the bottom of `src/git.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_relative_time_just_now() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 30, now), "just now");
    }

    #[test]
    fn test_format_relative_time_minutes() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 60, now), "1 minute ago");
        assert_eq!(format_relative_time_from(now - 300, now), "5 minutes ago");
    }

    #[test]
    fn test_format_relative_time_hours() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 3600, now), "1 hour ago");
        assert_eq!(format_relative_time_from(now - 7200, now), "2 hours ago");
    }

    #[test]
    fn test_format_relative_time_days() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 86400, now), "1 day ago");
        assert_eq!(format_relative_time_from(now - 259200, now), "3 days ago");
    }

    #[test]
    fn test_format_relative_time_months() {
        let now = 100_000_000;
        assert_eq!(format_relative_time_from(now - 2_592_000, now), "1 month ago");
        assert_eq!(format_relative_time_from(now - 7_776_000, now), "3 months ago");
    }

    #[test]
    fn test_format_relative_time_years() {
        let now = 100_000_000;
        assert_eq!(format_relative_time_from(now - 31_536_000, now), "1 year ago");
        assert_eq!(format_relative_time_from(now - 63_072_000, now), "2 years ago");
    }
}
```

**Step 2: Run tests to verify they fail**

Run: `cargo test --lib -- git::tests`
Expected: FAIL — `format_relative_time_from` does not exist yet

**Step 3: Refactor the function**

Replace the existing `format_relative_time` function in `src/git.rs` (lines 119-146) with:

```rust
/// Formats a Unix timestamp as a human-readable relative time string,
/// relative to the given `now` timestamp. Both are seconds since Unix epoch.
pub fn format_relative_time_from(timestamp: i64, now: i64) -> String {
    let diff = now - timestamp;

    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        let mins = diff / 60;
        format!("{mins} minute{} ago", if mins == 1 { "" } else { "s" })
    } else if diff < 86400 {
        let hours = diff / 3600;
        format!("{hours} hour{} ago", if hours == 1 { "" } else { "s" })
    } else if diff < 2_592_000 {
        let days = diff / 86400;
        format!("{days} day{} ago", if days == 1 { "" } else { "s" })
    } else if diff < 31_536_000 {
        let months = diff / 2_592_000;
        format!("{months} month{} ago", if months == 1 { "" } else { "s" })
    } else {
        let years = diff / 31_536_000;
        format!("{years} year{} ago", if years == 1 { "" } else { "s" })
    }
}

/// Convenience wrapper that uses the current system time.
pub fn format_relative_time(timestamp: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is before Unix epoch")
        .as_secs() as i64;

    format_relative_time_from(timestamp, now)
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test --lib -- git::tests`
Expected: all 6 tests PASS

**Step 5: Commit**

```bash
git add src/git.rs
git commit -m "refactor: make format_relative_time testable with deterministic input"
```

---

### Task 3: Test `get_repo_entries` with a temporary git repository

Create tests that build a real (temporary) git repo with known files and commits, then verify `get_repo_entries` returns the correct data.

**Files:**
- Modify: `src/git.rs` (append to the `#[cfg(test)]` module)

**Step 1: Write the test for basic repo entry listing**

Add these tests inside the existing `#[cfg(test)] mod tests` block in `src/git.rs`:

```rust
    /// Creates a temporary git repo with an initial commit containing the given files.
    /// Returns the path to the repo directory.
    fn create_test_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let repo = Repository::init(dir.path()).expect("failed to init repo");

        // Configure a test author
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

        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            "Initial commit",
            &tree,
            &[],
        )
        .unwrap();

        dir
    }

    #[test]
    fn test_get_repo_entries_lists_files() {
        let dir = create_test_repo(&[
            ("README.md", "# Hello"),
            ("Cargo.toml", "[package]"),
        ]);

        let entries = get_repo_entries(dir.path()).unwrap();

        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"README.md"));
        assert!(names.contains(&"Cargo.toml"));
        assert_eq!(entries.len(), 2);

        // Both should be files, not directories
        for entry in &entries {
            assert!(!entry.is_dir);
        }
    }

    #[test]
    fn test_get_repo_entries_directories_sorted_first() {
        let dir = create_test_repo(&[
            ("README.md", "# Hello"),
            ("src/main.rs", "fn main() {}"),
        ]);

        let entries = get_repo_entries(dir.path()).unwrap();

        assert_eq!(entries.len(), 2);
        // Directory "src" should come before file "README.md"
        assert_eq!(entries[0].name, "src");
        assert!(entries[0].is_dir);
        assert_eq!(entries[1].name, "README.md");
        assert!(!entries[1].is_dir);
    }

    #[test]
    fn test_get_repo_entries_commit_message() {
        let dir = create_test_repo(&[
            ("hello.txt", "hello world"),
        ]);

        let entries = get_repo_entries(dir.path()).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].last_commit_message, "Initial commit");
    }

    #[test]
    fn test_get_repo_entries_not_a_repo() {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let result = get_repo_entries(dir.path());
        assert!(result.is_err());
    }
```

**Step 2: Run tests to verify they fail**

Run: `cargo test --lib -- git::tests`
Expected: FAIL — `create_test_repo` and the new tests don't compile/pass yet because `tempfile` needs to be imported

**Step 3: Add the tempfile import inside the test module**

At the top of the `#[cfg(test)] mod tests` block, the `use super::*;` already imports everything from the parent. The `tempfile` crate is available as a dev-dependency. No additional import needed — `tempfile::tempdir()` works directly.

**Step 4: Run tests to verify they pass**

Run: `cargo test --lib -- git::tests`
Expected: all 10 tests PASS (6 from Task 2 + 4 new)

**Step 5: Commit**

```bash
git add src/git.rs
git commit -m "test: add unit tests for get_repo_entries with temp git repos"
```

---

### Task 4: Test `get_repo_entries` with multiple commits (last commit tracking)

Add a test that creates multiple commits and verifies the "last commit" per file is correct.

**Files:**
- Modify: `src/git.rs` (append to the `#[cfg(test)]` module)

**Step 1: Write the failing test**

Add this helper and test inside the `#[cfg(test)] mod tests` block:

```rust
    /// Adds a commit to an existing repo, modifying/adding the given files.
    fn add_commit(repo_path: &std::path::Path, files: &[(&str, &str)], message: &str) {
        let repo = Repository::open(repo_path).unwrap();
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

        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            message,
            &tree,
            &[&head],
        )
        .unwrap();
    }

    #[test]
    fn test_get_repo_entries_tracks_last_commit_per_file() {
        let dir = create_test_repo(&[
            ("file_a.txt", "initial content a"),
            ("file_b.txt", "initial content b"),
        ]);

        // Second commit only modifies file_a
        add_commit(dir.path(), &[("file_a.txt", "updated content a")], "Update file A");

        let entries = get_repo_entries(dir.path()).unwrap();

        let entry_a = entries.iter().find(|e| e.name == "file_a.txt").unwrap();
        let entry_b = entries.iter().find(|e| e.name == "file_b.txt").unwrap();

        assert_eq!(entry_a.last_commit_message, "Update file A");
        assert_eq!(entry_b.last_commit_message, "Initial commit");
    }
```

**Step 2: Run tests to verify they fail (or pass)**

Run: `cargo test --lib -- git::tests::test_get_repo_entries_tracks_last_commit_per_file`
Expected: PASS if the revwalk logic is correct (this validates existing code)

**Step 3: Commit**

```bash
git add src/git.rs
git commit -m "test: add multi-commit test for last-commit-per-file tracking"
```

---

### Task 5: Test the App struct

Simple tests for the `App` state struct.

**Files:**
- Modify: `src/ui.rs` (add `#[cfg(test)]` module)

**Step 1: Write the tests**

Add to the bottom of `src/ui.rs`:

```rust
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
```

**Step 2: Run tests to verify they pass**

Run: `cargo test --lib -- ui::tests`
Expected: PASS

**Step 3: Commit**

```bash
git add src/ui.rs
git commit -m "test: add unit tests for App struct"
```

---

### Task 6: Create README.md

**Files:**
- Create: `README.md`

**Step 1: Write the README**

Create `README.md` with:

```markdown
# projects

A terminal user interface (TUI) for viewing git repositories, similar to browsing a repository on GitHub.

## Features

- Browse committed files in the repository root
- See the last commit message and relative date for each file/directory
- Directories are sorted before files, just like on GitHub

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (edition 2024)
- A C compiler (`cc`) — required to build the `libgit2` and `libssh2` native dependencies

On macOS, Xcode Command Line Tools provides the C compiler:

```sh
xcode-select --install
```

## Build

```sh
cargo build
```

For an optimized release build:

```sh
cargo build --release
```

## Run

From inside any git repository:

```sh
cargo run
```

Or point it at a specific path:

```sh
cargo run -- /path/to/repo
```

Press **q** or **Esc** to quit.

## Run Tests

```sh
cargo test
```

## Project Structure

```
src/
  main.rs   — Entry point, terminal setup, event loop
  git.rs    — Git data retrieval using libgit2
  ui.rs     — TUI rendering using ratatui
```
```

**Step 2: Verify the README renders correctly**

Skim through it to confirm formatting is correct.

**Step 3: Commit**

```bash
git add README.md
git commit -m "docs: add README with build, run, and test instructions"
```

---

### Task 7: Run all tests and verify everything works

**Step 1: Run the full test suite**

Run: `cargo test`
Expected: All tests pass (12 total: 6 time formatting + 4 repo entries + 1 multi-commit + 1 not-a-repo... wait, let me recount: 6 time + 4 repo + 1 multi-commit = 11 in git.rs, 2 in ui.rs = 13 total)

**Step 2: Run clippy for lint warnings**

Run: `cargo clippy -- -D warnings`
Expected: No warnings

**Step 3: Verify the program builds and runs**

Run: `cargo run` (in a real terminal, quit with 'q')

**Step 4: Final commit if any fixes were needed**

Only if clippy or tests revealed issues that needed fixing.
