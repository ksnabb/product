# Configurable Issue Metadata Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add YAML front matter metadata to issues, configurable via `.projects/config.toml`, displayed as columns in the Issues tab.

**Architecture:** Add a `toml` crate for config parsing. Parse YAML front matter by hand (simple `key: value` pairs between `---` delimiters — avoids adding a `serde_yaml` dependency). Store metadata as `HashMap<String, String>` on `Issue`. Load config at startup alongside issues. Display configured fields as table columns. Sort issues by status order from config.

**Tech Stack:** Rust, `toml` crate (new dependency), hand-rolled front matter parser, existing `ratatui`/`git2` stack.

---

### Task 1: Add `toml` dependency

**Files:**
- Modify: `Cargo.toml:8` (add `toml` and `serde` to dependencies)

**Step 1: Add the dependencies**

Add `toml` and `serde` (with derive feature) to `Cargo.toml`:

```toml
[dependencies]
ratatui = "0.29"
color-eyre = "0.6"
git2 = "0.20"
toml = "0.8"
serde = { version = "1", features = ["derive"] }
```

**Step 2: Verify it compiles**

Run: `cargo build`
Expected: Compiles successfully (no code changes yet, just new dependencies)

**Step 3: Commit**

```bash
git add Cargo.toml Cargo.lock
git commit -m "chore: add toml and serde dependencies for issue metadata config"
```

---

### Task 2: Create config module with tests

**Files:**
- Create: `src/config.rs`
- Modify: `src/main.rs:1` (add `mod config;`)

**Step 1: Write the failing tests**

Create `src/config.rs` with the config types and test module. The tests should cover: loading a valid config, missing config file returns defaults, and field lookup.

```rust
use std::path::Path;

use serde::Deserialize;

/// One configurable metadata field for issues.
#[derive(Debug, Clone, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub values: Vec<String>,
    pub default: String,
}

/// Project-level configuration loaded from `.projects/config.toml`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectConfig {
    #[serde(default)]
    pub issue_fields: Vec<FieldDef>,
}

/// Loads project config from `<base>/.projects/config.toml`.
/// Returns default config if the file doesn't exist.
pub fn load_config(base: &Path) -> ProjectConfig {
    let config_path = base.join(".projects").join("config.toml");
    let Ok(content) = std::fs::read_to_string(&config_path) else {
        return ProjectConfig::default();
    };
    toml::from_str(&content).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_config_with_fields() {
        let dir = tempfile::tempdir().unwrap();
        let projects_dir = dir.path().join(".projects");
        std::fs::create_dir_all(&projects_dir).unwrap();
        std::fs::write(
            projects_dir.join("config.toml"),
            r#"
[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["low", "medium", "high"]
default = "medium"
"#,
        )
        .unwrap();

        let config = load_config(dir.path());
        assert_eq!(config.issue_fields.len(), 2);
        assert_eq!(config.issue_fields[0].name, "status");
        assert_eq!(config.issue_fields[0].values, vec!["triage", "planned", "in-progress", "done"]);
        assert_eq!(config.issue_fields[0].default, "triage");
        assert_eq!(config.issue_fields[1].name, "priority");
        assert_eq!(config.issue_fields[1].default, "medium");
    }

    #[test]
    fn test_load_config_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let config = load_config(dir.path());
        assert!(config.issue_fields.is_empty());
    }

    #[test]
    fn test_load_config_invalid_toml() {
        let dir = tempfile::tempdir().unwrap();
        let projects_dir = dir.path().join(".projects");
        std::fs::create_dir_all(&projects_dir).unwrap();
        std::fs::write(projects_dir.join("config.toml"), "not valid {{{{ toml").unwrap();

        let config = load_config(dir.path());
        assert!(config.issue_fields.is_empty()); // falls back to default
    }
}
```

**Step 2: Add `mod config;` to main.rs**

Add `mod config;` to `src/main.rs` line 1 (alongside the other module declarations):

```rust
mod config;
mod git;
mod history;
mod issues;
mod ui;
```

**Step 3: Run tests to verify they pass**

Run: `cargo test config`
Expected: All 3 tests pass

**Step 4: Commit**

```bash
git add src/config.rs src/main.rs
git commit -m "feat: add config module for project configuration"
```

---

### Task 3: Add front matter parsing to issues module

**Files:**
- Modify: `src/issues.rs` (update `Issue` struct, update `get_issues` function, add parsing helper, add tests)

**Step 1: Write the failing tests for front matter parsing**

Add these tests to the existing `#[cfg(test)] mod tests` block in `src/issues.rs`:

```rust
#[test]
fn test_parse_front_matter_extracts_metadata() {
    let dir = create_issues_dir(&[(
        "issue.md",
        "---\nstatus: planned\npriority: high\n---\n# My Issue\n\nDescription here.",
    )]);
    let issues = get_issues(dir.path());
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].title, "# My Issue");
    assert_eq!(issues[0].metadata.get("status").unwrap(), "planned");
    assert_eq!(issues[0].metadata.get("priority").unwrap(), "high");
}

#[test]
fn test_no_front_matter_gives_empty_metadata() {
    let dir = create_issues_dir(&[(
        "issue.md",
        "# Plain Issue\n\nNo front matter here.",
    )]);
    let issues = get_issues(dir.path());
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].title, "# Plain Issue");
    assert!(issues[0].metadata.is_empty());
}

#[test]
fn test_front_matter_with_empty_values() {
    let dir = create_issues_dir(&[(
        "issue.md",
        "---\nstatus:\n---\n# Issue Title",
    )]);
    let issues = get_issues(dir.path());
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].metadata.get("status").unwrap(), "");
}

#[test]
fn test_front_matter_only_no_title() {
    let dir = create_issues_dir(&[(
        "issue.md",
        "---\nstatus: done\n---\n",
    )]);
    let issues = get_issues(dir.path());
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].title, "(untitled)");
    assert_eq!(issues[0].metadata.get("status").unwrap(), "done");
}
```

**Step 2: Run tests to verify they fail**

Run: `cargo test issues`
Expected: FAIL — `Issue` has no `metadata` field

**Step 3: Update the Issue struct and parsing logic**

Update `src/issues.rs` to:

```rust
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use color_eyre::eyre::WrapErr;

/// Represents one issue loaded from a markdown file.
pub struct Issue {
    pub title: String,
    pub path: PathBuf,
    pub metadata: HashMap<String, String>,
}

/// Parses YAML-like front matter from issue content.
/// Returns (metadata, remaining_content_after_front_matter).
/// Front matter is delimited by `---` on the first line and a closing `---`.
fn parse_front_matter(content: &str) -> (HashMap<String, String>, &str) {
    let mut metadata = HashMap::new();

    // Front matter must start with `---` on the first line
    let Some(rest) = content.strip_prefix("---") else {
        return (metadata, content);
    };
    let rest = rest.strip_prefix('\n').unwrap_or(rest);

    // Find the closing `---`
    let Some(end_pos) = rest.find("\n---") else {
        // No closing delimiter — treat entire content as normal (no front matter)
        return (HashMap::new(), content);
    };

    let front_matter_block = &rest[..end_pos];
    let after = &rest[end_pos + 4..]; // skip "\n---"
    let after = after.strip_prefix('\n').unwrap_or(after);

    // Parse simple `key: value` lines
    for line in front_matter_block.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            metadata.insert(key.trim().to_string(), value.trim().to_string());
        }
    }

    (metadata, after)
}

/// Reads `.md` files from `<base>/.projects/issues/`, extracting front matter
/// and the first `#` heading as title.
/// Returns issues sorted alphabetically by filename. Returns empty vec if directory doesn't exist.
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
            let (metadata, body) = parse_front_matter(&content);
            let title = body.lines().next().unwrap_or("(untitled)").to_string();
            let title = if title.is_empty() { "(untitled)".to_string() } else { title };
            Some((file_name, Issue { title, path: entry.path(), metadata }))
        })
        .collect();

    issues.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    issues.into_iter().map(|(_, issue)| issue).collect()
}

/// Reads the full content of an issue file.
pub fn get_issue_content(path: &Path) -> color_eyre::Result<String> {
    std::fs::read_to_string(path)
        .wrap_err_with(|| format!("failed to read issue at {}", path.display()))
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test issues`
Expected: All issue tests pass (both old and new)

**Step 5: Commit**

```bash
git add src/issues.rs
git commit -m "feat: parse YAML front matter metadata from issue files"
```

---

### Task 4: Wire config into App and sort issues by status

**Files:**
- Modify: `src/ui.rs` (add `config` field to `App`, update `App::new` signature)
- Modify: `src/main.rs` (load config, pass to `App::new`, sort issues by status)

**Step 1: Write a failing test for status-based issue sorting**

Add to `src/issues.rs` test module:

```rust
#[test]
fn test_sort_issues_by_field() {
    let dir = create_issues_dir(&[
        ("a-done.md", "---\nstatus: done\n---\n# Done Issue"),
        ("b-triage.md", "---\nstatus: triage\n---\n# Triage Issue"),
        ("c-planned.md", "---\nstatus: planned\n---\n# Planned Issue"),
    ]);
    let mut issues = get_issues(dir.path());
    let status_order = vec!["triage", "planned", "in-progress", "done"];
    sort_issues_by_field(&mut issues, "status", &status_order);
    assert_eq!(issues[0].title, "# Triage Issue");
    assert_eq!(issues[1].title, "# Planned Issue");
    assert_eq!(issues[2].title, "# Done Issue");
}

#[test]
fn test_sort_issues_missing_status_comes_first() {
    let dir = create_issues_dir(&[
        ("a-done.md", "---\nstatus: done\n---\n# Done Issue"),
        ("b-no-status.md", "# No Status Issue"),
    ]);
    let mut issues = get_issues(dir.path());
    let status_order = vec!["triage", "planned", "in-progress", "done"];
    sort_issues_by_field(&mut issues, "status", &status_order);
    // Missing status → not in values list → sorted before known values (index usize::MAX sorts last,
    // but we want missing to act as "needs triage" so they come first)
    assert_eq!(issues[0].title, "# No Status Issue");
    assert_eq!(issues[1].title, "# Done Issue");
}
```

**Step 2: Run tests to verify they fail**

Run: `cargo test sort_issues`
Expected: FAIL — `sort_issues_by_field` doesn't exist

**Step 3: Add `sort_issues_by_field` function to `src/issues.rs`**

Add this public function before the `#[cfg(test)]` block:

```rust
/// Sorts issues in place by a metadata field's position in the given values list.
/// Issues missing the field sort first (they likely need triage).
/// Issues with the same field value retain their relative filename order.
pub fn sort_issues_by_field(issues: &mut [Issue], field: &str, values: &[impl AsRef<str>]) {
    issues.sort_by(|a, b| {
        let a_val = a.metadata.get(field);
        let b_val = b.metadata.get(field);
        let a_pos = a_val.and_then(|v| values.iter().position(|x| x.as_ref() == v));
        let b_pos = b_val.and_then(|v| values.iter().position(|x| x.as_ref() == v));
        // None (missing/unknown) sorts before Some (known values)
        match (a_pos, b_pos) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(a), Some(b)) => a.cmp(&b),
        }
    });
}
```

**Step 4: Run tests to verify they pass**

Run: `cargo test sort_issues`
Expected: PASS

**Step 5: Update `App` struct to hold config and update `App::new`**

In `src/ui.rs`, add the config field to the `App` struct:

1. Add import at top: `use crate::config::ProjectConfig;`
2. Add field to `App`: `pub config: ProjectConfig,`
3. Update `App::new` signature to accept `config: ProjectConfig` and store it
4. Update all test calls to `App::new` to pass `ProjectConfig::default()` as the new parameter

The `App::new` signature becomes:

```rust
pub fn new(
    entries: Vec<RepoEntry>,
    repo_path: PathBuf,
    issues: Vec<Issue>,
    commits: Vec<crate::history::CommitEntry>,
    config: ProjectConfig,
) -> Self {
```

And in the constructor body, add: `config,`

**Step 6: Update `main.rs` to load config and sort issues**

In `src/main.rs`, after loading issues but before creating `App`:

```rust
let config = config::load_config(&path);
let mut issues = issues::get_issues(&path);

// Sort issues by status if a status field is configured
if let Some(status_field) = config.issue_fields.iter().find(|f| f.name == "status") {
    issues::sort_issues_by_field(&mut issues, "status", &status_field.values);
}

// ... existing commits loading ...

let mut app = App::new(entries, path, issues, commits, config);
```

**Step 7: Run all tests**

Run: `cargo test`
Expected: All tests pass

**Step 8: Commit**

```bash
git add src/issues.rs src/ui.rs src/main.rs
git commit -m "feat: sort issues by status field from config"
```

---

### Task 5: Display metadata columns in the Issues tab

**Files:**
- Modify: `src/ui.rs` (`render_issues_list` function)

**Step 1: Update `render_issues_list` to show metadata columns**

Replace the `render_issues_list` function in `src/ui.rs`:

```rust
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
```

**Step 2: Run all tests and clippy**

Run: `cargo test && cargo clippy`
Expected: All tests pass, no clippy warnings

**Step 3: Commit**

```bash
git add src/ui.rs
git commit -m "feat: display configured metadata fields as columns in Issues tab"
```

---

### Task 6: Apply default metadata values for display

This is already handled in Task 5 — when rendering, if an issue is missing a metadata value, we show the field's configured default. No additional code needed. This task is for verification only.

**Step 1: Write a manual test scenario**

Create a `.projects/config.toml` in the project root (for manual testing only):

```toml
[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["low", "medium", "high"]
default = "medium"
```

**Step 2: Run the TUI**

Run: `cargo run`
Expected: The Issues tab shows "Title", "Status", and "Priority" columns. Issues with front matter show their values. Issues without front matter show "triage" and "medium" as defaults.

**Step 3: Commit the config file**

```bash
git add .projects/config.toml
git commit -m "feat: add default project config with status and priority fields"
```

---

### Task 7: Add front matter to existing issue files

**Files:**
- Modify: Each `.md` file in `.projects/issues/`

**Step 1: Add front matter to existing issues**

Add a `---\nstatus: <value>\n---` block at the top of each issue file, before the `#` heading. Choose appropriate status values based on the issue content. For example, the `add-git-history-tab.md` is already done (the History tab exists), so mark it `done`. The others are `triage` or `planned`.

Review each file and add appropriate metadata.

**Step 2: Run the TUI to verify**

Run: `cargo run`
Expected: All issues show with their status values in the Status column.

**Step 3: Commit**

```bash
git add .projects/issues/
git commit -m "feat: add status metadata to existing issue files"
```

---

### Task 8: Update writing-issues skill documentation

**Files:**
- Modify: `.claude/skills/writing-issues/SKILL.md`

**Step 1: Update the skill documentation**

Add a new section after "## Issue Structure" explaining front matter:

```markdown
## Metadata (Front Matter)

Issues support optional YAML front matter for structured metadata. Front matter is placed at the top of the file, before the `#` title, delimited by `---`:

```markdown
---
status: planned
priority: high
---
# Issue title here

## Context
...
```

### Available fields

Metadata fields are configured per project in `.projects/config.toml`:

```toml
[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["low", "medium", "high"]
default = "medium"
```

Each field definition specifies:
- `name`: The field key used in front matter
- `values`: Allowed values (used for sorting and validation)
- `default`: Value displayed when the field is omitted from an issue

### Rules for front matter

1. **Front matter is optional.** Issues without front matter work fine — defaults from the config are used for display.
2. **Place front matter before the title.** The `---` block must be the very first thing in the file.
3. **Use simple `key: value` format.** One field per line, no nested structures.
4. **Always include `status`.** When creating a new issue, set `status: triage` (or omit it to get the default).
```

Also update the example in "### Good issue" to include front matter:

```markdown
---
status: planned
priority: medium
---
# Add stash list to the TUI
...
```

**Step 2: Commit**

```bash
git add .claude/skills/writing-issues/SKILL.md
git commit -m "docs: update writing-issues skill with front matter documentation"
```

---

### Task 9: Final integration test and cleanup

**Step 1: Run full test suite**

Run: `cargo test`
Expected: All tests pass

**Step 2: Run clippy**

Run: `cargo clippy`
Expected: No warnings

**Step 3: Manual smoke test**

Run: `cargo run`
Expected:
- Issues tab shows Title, Status, and Priority columns
- Issues are sorted by status order (triage first, done last)
- Issues without front matter show default values
- All other tabs (Files, History) still work
- Navigation (arrows, Enter, Esc, Tab) works in Issues tab

**Step 4: Final commit if any cleanup needed**

Only if there are remaining changes.
