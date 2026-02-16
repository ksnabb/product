---
status: planned
priority: medium
effort: medium
---
# Add git branches tab to the TUI

## Context

The TUI currently has two tabs: "Files" and "Issues". Git branch information is not visible anywhere in the application — users must switch to a terminal to see branches.

The tab system is defined in `src/ui.rs` with the `Tab` enum and rendered using `ratatui::widgets::Tabs`. The `App` struct holds the current tab state and each tab has its own table state for list navigation. Git data is loaded in `src/git.rs` using the `git2` crate. The interaction model for tabs is: `Tab` cycles between tabs, `j/k` or arrow keys navigate lists, and `Right/Enter` opens details.

## Requirements

- Add a "Branches" tab after the existing "Files" and "Issues" tabs
- List both local and remote branches
- For each branch, show:
  - Branch name (e.g., `main`, `feature/login`)
  - Whether it is local or remote (e.g., prefix with `local` / `remote`, or use a visual indicator)
  - The latest commit message on that branch
  - The relative timestamp of the latest commit
- Indicate the currently checked-out branch (e.g., highlight it or mark it with `*`)
- Sort branches: current branch first, then local branches alphabetically, then remote branches alphabetically
- Handle the empty state: show "No branches" if the repository has no branches

## Technical Notes

- `git2::Repository::branches(Some(BranchType::Local))` and `branches(Some(BranchType::Remote))` enumerate local and remote branches respectively
- `branch.get().peel_to_commit()` gives the tip commit for message and timestamp
- `repo.head()` identifies the current branch for highlighting
- Add branch data loading in `src/git.rs` alongside existing functions
- Add the `Branches` variant to the `Tab` enum in `src/ui.rs` and update the tab cycling logic
- Follow the existing pattern: dedicated table state, render function, and list navigation

## Related Issues

- `add-git-history-tab.md` — The history tab overlaps with this issue: both surface branch information. The branches tab lists branches as a flat list with their tip commits, while the history tab shows the full commit graph with branch/merge structure. These could potentially be combined into a single tab, or they may complement each other. Consider which is implemented first when designing tab ordering.

## Acceptance Criteria

- `cargo test` passes with new tests for branch loading
- Branches tab appears and cycles correctly with Tab key (Files → Issues → Branches → Files)
- Both local and remote branches are listed
- Current branch is visually distinguished
- Empty state handled gracefully
