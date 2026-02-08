---
status: triage
priority: low
---
# Add `projects init` command to set up repository folder structure

## Context

The `projects` TUI application expects a `.projects/issues/` directory structure inside a git repository to function (see `src/issues.rs` which reads from `.projects/issues/`). Currently, users must manually create this folder structure. There is no CLI subcommand to initialize a repository for use with the application.

Right now the binary only runs as a TUI browser (`cargo run` or `cargo run -- /path/to/repo`). Arguments are handled minimally in `src/main.rs:16-19` — the first positional arg is treated as a repo path.

## Requirements

- Add a `projects init` subcommand that sets up a git repository for use with this application
- When run, `init` must create the `.projects/issues/` directory if it doesn't already exist
- `init` should be idempotent — running it twice on the same repo causes no errors and changes nothing the second time
- `init` should print a brief confirmation of what it created (or that everything was already in place)
- `init` should work from any directory inside a git repository (use `Repository::discover()` to find the repo root, consistent with existing behavior)
- `init` should accept an optional path argument: `projects init /path/to/repo`
- The existing default behavior (`projects` with no subcommand) must continue to launch the TUI as before — no breaking changes
- The subcommand architecture should be extensible so future commands can be added easily

## Technical Notes

- Consider using the `clap` crate for argument parsing, as the current manual `std::env::args().nth(1)` approach won't scale to subcommands. `clap` with derive macros is idiomatic for Rust CLIs.
- Alternatively, a lightweight approach: check if the first arg is `"init"` and branch accordingly. This avoids a new dependency but is less extensible.
- The init command should locate the repo root via `git2::Repository::discover()` (already used in `src/git.rs`) and create `.projects/issues/` relative to the repo working directory.
- Future init work could include: creating a `.projects/config.toml`, adding `.projects/` to `.gitignore` (or not — depending on whether issues should be tracked in git), creating template issues, etc.

## Acceptance Criteria

- `cargo run -- init` creates `.projects/issues/` in the current repo and prints confirmation
- `cargo run -- init /path/to/repo` creates the structure in the specified repo
- Running `init` when the structure already exists prints "already initialized" (or similar) and exits cleanly
- Running `projects` with no args still launches the TUI (no regression)
- `cargo test` passes with tests covering the init logic
- `cargo clippy` passes with no new warnings
