# Issues Tab Design

## Summary

Add an Issues tab to the TUI for browsing issues stored as markdown files in `.projects/issues/`. Users switch between Files and Issues tabs with the Tab key. Issues are listed by title (first line of each `.md` file), and can be opened for full-content viewing with the right arrow key.

## Data Layer (`src/issues.rs`)

New module, separate from git logic.

### Structs

- `Issue` — fields: `title: String`, `path: PathBuf`

### Functions

- `get_issues(repo_path: &Path) -> Vec<Issue>` — reads `.md` files from `<repo_path>/.projects/issues/`, extracts first line as title, sorted alphabetically by filename. Returns empty vec if directory doesn't exist.
- `get_issue_content(path: &Path) -> Result<String>` — reads full file content for detail view.

## App State (`src/ui.rs`)

### New types

- `Tab` enum: `Files`, `Issues`

### New fields on `App`

- `current_tab: Tab`
- `issues: Vec<Issue>`
- `issues_table_state: TableState`
- `viewing_issue: Option<String>` — full content when viewing an issue
- `issue_scroll: u16` — scroll offset for detail view

### New methods on `App`

- `switch_tab()` — toggle between Files and Issues
- `open_issue()` — load selected issue content into `viewing_issue`
- `close_issue()` — set `viewing_issue` to `None`, reset scroll

Issues loaded once at startup.

## UI Rendering (`src/ui.rs`)

- Tab bar at top: `[Files] [Issues]`, active tab highlighted with reversed colors
- Issues list: single-column table showing title, same row highlighting style as file tree
- Issue detail: `Paragraph` widget with raw text, scrollable with up/down
- Status bar hints update per context:
  - Issues list: `Tab: files  ↑↓: navigate  →: open  Esc: quit`
  - Issue detail: `←: back  ↑↓: scroll  Esc: quit`

## Key Handling (`src/main.rs`)

- `Tab` — switch tab (only when not in issue detail view)
- `Right` — open issue (in Issues tab list view)
- `Left` — close issue detail (in Issues tab detail view)
- `Up/Down` — scroll in detail view, navigate in list view
- Dispatch based on `current_tab` and `viewing_issue` state

## Testing

### `src/issues.rs` tests

- `test_get_issues_reads_from_directory`
- `test_get_issues_empty_directory`
- `test_get_issues_no_directory`
- `test_get_issues_sorted_by_filename`
- `test_get_issue_content`
- `test_get_issues_ignores_non_md_files`

### `src/ui.rs` tests

- `test_switch_tab`
- `test_open_and_close_issue`

All tests use `tempfile::TempDir` and inline `#[cfg(test)]` modules.
