---
status: planned
priority: medium
---
# Show project name on all pages in the TUI

## Context

The TUI currently has no indication of which project/repository the user is browsing. The tab bar at the top shows only tab names ("Files", "Issues", "History") and the content blocks have generic titles like "Repository Files", "Issues", "History". When a user has multiple repositories, there is no way to tell which one is currently open without looking at the terminal's working directory.

The project name should be read from `.product/config.toml`. When `product init` is run, the project name should default to the folder name of the repository root. Users can later change it by editing the `name` field in `.product/config.toml`.

The rendering is handled in `src/ui.rs`. The `render` function builds a three-row vertical layout: tab bar (row 0), main content (row 1), and status bar (row 2). The `App` struct already stores `repo_path: PathBuf` which contains the repository root path. Configuration loading lives in `src/config.rs`.

## Requirements

- Add a `name` field to `.product/config.toml` for the project name
- `product init` should set the `name` field to the folder name of the repository root by default
- The project name is read from `.product/config.toml` at startup and stored in `App`
- If the `name` field is missing from the config, fall back to the folder name of `App.repo_path`
- Display the project name on every view in the TUI (all tabs and their detail views)
- The project name should be visible without interfering with existing navigation or content

## Technical Notes

- `src/config.rs` handles loading `.product/config.toml`. Add a top-level `name` field to the `Config` struct.
- The config TOML would look like:
  ```toml
  name = "my-project"

  [[issue_fields]]
  name = "status"
  ...
  ```
- `product init` (in `src/main.rs` or a dedicated init module) should write the `name` field when creating the config file, defaulting to the repo folder name.
- `App.repo_path` holds the repository path. Use `.file_name()` to extract the folder name as fallback when `name` is not set in the config.
- **Placement: tab bar row (row 0).** Display the project name on the left side of the tab bar, before the tab titles. The `Tabs` widget in `src/ui.rs:render()` currently has no `.block()`. Wrap it in a `Block` with the project name as the block title. This keeps the name visible on every view without taking extra vertical space. The result should look like:
  ```
   product   Files │ Issues │ History
  ```
- Keep the display concise — just the project name, not the full path.
