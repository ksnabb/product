# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Development Commands

```sh
cargo build                    # Debug build
cargo build --release          # Release build
cargo run                      # Run TUI in current git repo
cargo run -- /path/to/repo     # Run TUI against a specific repo
cargo test                     # Run all tests
cargo test test_name           # Run a single test by name
cargo clippy                   # Lint (Rust edition 2024 — supports let chains)
```

Requires a C compiler (`cc`) for native `libgit2`/`libssh2` dependencies.

## Architecture

A terminal UI for browsing git repositories (GitHub-style file browser + issue tracker).

**Modules:**

- `src/main.rs` — Entry point, terminal setup, event loop. Key handling dispatches based on current `Tab` and view state (list vs detail).
- `src/git.rs` — Git data via `libgit2`: lists tree entries at any path, finds per-file last commit via single revwalk with early exit, reads file content with binary detection.
- `src/ui.rs` — TUI rendering via `ratatui`. Owns `App` state struct. Two tabs (Files/Issues), each with list and detail views.
- `src/issues.rs` — Reads markdown issues from `.projects/issues/` directory. Parses YAML front matter for metadata (status, priority, etc.) and extracts title from first `#` heading.
- `src/config.rs` — Loads project configuration from `.projects/config.toml`. Defines issue metadata fields, their allowed values, and defaults.

**Key architectural decisions:**

- `color_eyre::install()` runs before `ratatui::init()` — panic hook ordering matters (restore terminal first, then print error).
- Git data loads before entering TUI so git errors print to normal stderr.
- `Repository::discover()` walks up to find `.git` (more forgiving than `open`).
- `format_relative_time_from(timestamp, now)` takes `now` as parameter for testability.
- When `$EDITOR` is set, Enter/Right opens files/issues in the editor (suspends TUI); otherwise opens inline detail view.

**Navigation model:** Arrow keys navigate lists (Up/Down) and drill into/out of items (Right/Left). Tab switches between Files and Issues tabs. Esc backs out of detail views or quits.

## Issues

Project issues live in `.projects/issues/` as markdown files. Each issue has YAML front matter with metadata fields, followed by the `#` title heading:

```markdown
---
status: in-progress
priority: high
---
# Issue title here

## Context
...
```

**Metadata fields** are configured in `.projects/config.toml`:
- `status`: triage | planned | in-progress | done (default: triage)
- `priority`: low | medium | high (default: medium)

When listing issues, read the front matter from each file to show status and priority alongside the title. Issues without front matter default to `status: triage`, `priority: medium`.

## Testing

Tests use `tempfile::TempDir` + `git2::Repository::init()` to create throwaway git repos. Helper functions `create_test_repo()` and `add_commit()` in `git.rs` tests handle repo setup. Tests are inline `#[cfg(test)]` modules in each source file.
