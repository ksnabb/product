---
status: done
priority: medium
effort: medium
---
# Auto-refresh views when filesystem or git repository changes

## Context

The TUI currently loads all data once at startup. Git entries are loaded in `main.rs:22` via `git::get_repo_entries()` and issues are loaded in `main.rs:23` via `issues::get_issues()`. After that, the only time data is re-read is when the user navigates into or out of a subdirectory in the Files tab (see `App::navigate_into()` and `App::navigate_up()` in `src/ui.rs`).

This means that if a user commits a new file to git, creates a new issue file in `.product/issues/`, or makes any other change to the repository while the TUI is running, the views remain stale until the application is restarted.

## Requirements

- The Files tab must reflect changes to the git repository (new commits, added/removed files) without requiring a restart
- The Issues tab must reflect new, modified, or deleted issue files in `.product/issues/` without requiring a restart
- Refreshing must not block the UI or cause visible lag during normal interaction
- The current selection position should be preserved across refreshes when possible (e.g., if the selected file still exists after refresh, keep it selected)
- Refreshing should happen automatically — the user should not need to press a key to trigger it

## Technical Notes

There are two reasonable approaches:

**Approach A: Polling on a timer.** The event loop in `main.rs` already polls with a 250ms timeout (`event::poll(Duration::from_millis(250))`). A simple approach is to track the last refresh time and re-read data periodically (e.g., every 2–5 seconds) when no key event occurs. This avoids adding dependencies and fits naturally into the existing loop structure. The refresh logic would call `git::get_repo_entries_at()` and `issues::get_issues()` and update `app.entries` and `app.issues`. This is the simpler approach.

**Approach B: Filesystem watching with `notify`.** Use the `notify` crate to watch the repository directory and `.product/issues/` for changes, triggering a refresh only when something actually changes. This is more efficient but adds a dependency and complexity (watcher thread, channel communication).

For either approach, the refresh logic should:
1. Re-read git entries for the current directory (`app.current_dir`) using `git::get_repo_entries_at(&app.repo_path, &app.current_dir)`
2. Re-read issues using `issues::get_issues(&app.repo_path)`
3. Update `app.entries` and `app.issues` in place
4. Preserve selection state — find the previously selected item by name in the new list and re-select it, falling back to clamping the index if the item no longer exists
5. If viewing a file or issue detail, the viewed content does not need live updating (refreshing the list is sufficient)

Key files to modify:
- `src/main.rs` — add refresh triggering (timer or watcher) to the event loop
- `src/ui.rs` — add a method like `App::refresh()` that re-reads data and preserves selection

## Acceptance Criteria

- New files committed to git appear in the Files tab within a few seconds
- New `.md` files added to `.product/issues/` appear in the Issues tab within a few seconds
- Deleted files/issues disappear from their respective views
- The selected row does not jump unexpectedly during a refresh
- `cargo test` passes — add tests for the selection-preservation logic
- No noticeable UI flicker or lag during refresh
