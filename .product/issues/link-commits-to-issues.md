---
status: triage
priority: medium
effort: medium
---
# Link commits to issues and show them in the issue detail view

## Context

The TUI has an Issues tab (list + detail view) and a History tab (commit list + detail view), but there is no connection between them. When looking at an issue, there is no way to see which commits contributed to solving it. This makes it hard to understand the progress and history of an issue.

The commit data is already loaded in `src/history.rs` (`CommitEntry` with `oid`, `summary`, etc.) and issues are loaded in `src/issues.rs`. The issue detail view in `src/ui.rs` (`render_issue_detail`) currently just renders the raw markdown content. The app state in `App` already holds both `commits: Vec<CommitEntry>` and `issues: Vec<Issue>`.

## Requirements

- Define a convention for referencing issues from commit messages. Use the issue filename (without `.md` extension) as the identifier, e.g. a commit message containing `[add-branches-tab]` or `fixes: add-branches-tab` links that commit to the `add-branches-tab.md` issue.
- When opening an issue detail view, scan loaded commits for references to that issue's filename and collect matching commits.
- Display linked commits in the issue detail view — below the issue content, show a "Linked Commits" section listing each matching commit's short hash, summary, author, and relative date.
- The linked commits section should be visually separated from the issue markdown content (e.g. a divider line or distinct header).
- If no commits reference the issue, don't show the linked commits section at all.

## Technical Notes

- The issue filename (stem) is already derivable from `Issue.path` — use `path.file_stem()` to get the identifier.
- Commit scanning can be a simple substring search of `CommitEntry.summary` (or full message if available) for the issue filename stem. Consider checking for the pattern `[issue-name]` to avoid false positives (e.g. a commit mentioning "add" matching an issue named `add-something.md`).
- The `get_commit_detail` function in `src/history.rs` shows how commit info is formatted — reuse similar formatting for the linked commits list.
- The linked commits list doesn't need to be interactive (no navigation into individual commits from the issue view) in the first version, but showing the information inline is the minimum.
- The `App::open_issue` method in `src/ui.rs` currently loads just the file content. It will need to also resolve linked commits and append or store them alongside the issue content.

## Acceptance Criteria

- A commit with `[some-issue-name]` in its message appears in the linked commits section when viewing the `some-issue-name.md` issue.
- Commits without any issue reference don't appear in any issue's linked commits.
- The issue detail view renders cleanly with zero, one, or many linked commits.
- `cargo test` passes with tests covering the commit-to-issue matching logic.
- `cargo clippy` passes with no new warnings.
