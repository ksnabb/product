---
status: done
priority: medium
effort: large
---
# Add git history tree view tab

## Context

The TUI currently has two tabs: "Files" and "Issues". There is no way to browse the commit history of the repository. Users must switch to `git log --graph` in a terminal to see how branches diverged and merged.

A git history tab would show the commit log as a navigable tree/graph, similar to `git log --oneline --graph --all`. This lets users see the full history at a glance: which branches existed, where they diverged, and where they merged back into main.

The tab system is defined in `src/ui.rs` with the `Tab` enum. The `App` struct holds per-tab state including table states for list navigation. Git data is loaded in `src/git.rs` using the `git2` crate (`Repository::discover()`). The interaction model is: `Tab` cycles tabs, arrow keys navigate lists, `Right/Enter` opens details.

## Requirements

- Add a "History" tab to the TUI (after Issues, or after Branches if that tab exists)
- Walk all commits reachable from all branches and tags using `git2::Revwalk`
- Display each commit as one row showing:
  - A text-based graph/tree column (lines like `*`, `|`, `\`, `/`, `|/`) showing branch/merge structure
  - Short commit hash (7 characters)
  - Commit subject (first line of message), truncated to fit
  - Author name
  - Relative timestamp (reuse existing `format_relative_time` helper)
- Show branch and tag names inline next to the commit they point to (like `git log --decorate`)
- The graph must correctly represent:
  - Linear history (single `*` and `|` column)
  - Branches diverging (new graph column)
  - Merge commits (graph lines converging)
- Arrow key Up/Down navigates the commit list
- Right/Enter on a commit opens a detail view showing full commit message and the diff stat (files changed, insertions, deletions)
- Left/Esc returns from the detail view to the list
- Handle edge cases: empty repository (show "No commits"), repository with a single commit

## Technical Notes

- `git2::Revwalk` with `set_sorting(Sort::TOPOLOGICAL | Sort::TIME)` gives a good ordering for graph drawing
- Push all branch tips and tags into the revwalk with `push_glob("refs/*")` to capture all reachable history
- For graph drawing, track "active columns" — each active branch line occupies a column. When a commit has multiple parents (merge), draw converging lines. When a commit is the start of a branch, add a new column
- Consider loading commits lazily or capping at a reasonable limit (e.g., 500 commits initially) to keep performance acceptable for large repos
- `repo.references()` or `repo.branches()` can map commit OIDs to branch/tag names for decoration
- For the detail view diff stat: `repo.diff_tree_to_tree()` between the commit tree and its parent tree, then `diff.stats()` gives file counts and line counts
- Add commit history data structures and loading functions in `src/git.rs`
- Add the `History` variant to the `Tab` enum and follow the existing rendering pattern in `src/ui.rs`

## Related Issues

- `add-branches-tab.md` — The branches tab overlaps with this issue: both surface branch information. The branches tab lists branches as a flat list with their tip commits, while the history tab shows the full commit graph with branch/merge structure. These could potentially be combined into a single tab, or they may complement each other. Consider which is implemented first when designing tab ordering.

## Acceptance Criteria

- `cargo test` passes with new tests for commit history loading
- History tab appears and cycles correctly with Tab key
- Commits display with a text-based graph showing branch/merge structure
- Branch and tag names appear next to their tip commits
- Navigating into a commit shows its full message and diff stat
- Performance is acceptable for repositories with hundreds of commits
- Empty state handled (show "No commits" for empty repos)
