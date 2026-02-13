# Design: `product init` command

## Summary

Add a `product init` subcommand that initializes a git repository for use with the product TUI. Creates `.product/issues/` directory and a default `.product/config.toml`.

## CLI Structure

Add `clap` dependency with derive macros. The CLI has an optional subcommand — when absent, launch the TUI (preserving current behavior).

```rust
#[derive(Parser)]
#[command(name = "product", about = "Terminal UI for browsing git repositories")]
struct Cli {
    /// Path to the repository (defaults to current directory)
    path: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize a repository for use with product
    Init {
        /// Path to the repository (defaults to current directory)
        path: Option<PathBuf>,
    },
}
```

Dispatch in `main()`:
- `None` -> existing TUI logic (path from top-level `path` field, defaults to cwd)
- `Some(Command::Init { path })` -> run init logic, no TUI

## Init Logic

New module `src/init.rs` with a single public function:

```rust
pub fn init(base: &Path) -> color_eyre::Result<()>
```

Steps:
1. `git2::Repository::discover(base)` to find the repo root
2. `fs::create_dir_all` for `.product/issues/` if it doesn't exist
3. Write `.product/config.toml` with default content if it doesn't exist
4. Print what was created, or "Already initialized" if everything existed

Default config.toml:
```toml
[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["high", "medium", "low"]
default = "medium"
```

Idempotency: check existence before creating each item. Never overwrite existing files.

## Changes to main.rs

- Replace manual `std::env::args().nth(1)` with `Cli::parse()`
- Match on `cli.command` to dispatch init vs TUI
- TUI path comes from `cli.path` (top-level field)
- No changes to TUI behavior

## Testing

Inline `#[cfg(test)]` module in `src/init.rs` using `tempfile::TempDir` + `git2::Repository::init()`.

Test cases:
1. Init creates `.product/issues/` and `.product/config.toml` with expected content
2. Init is idempotent — running twice succeeds, doesn't overwrite config
3. Init preserves existing custom config content
4. Init fails gracefully outside a git repo

## Decisions

- `.product/` is version-controlled (no .gitignore entry)
- Uses `clap` with derive macros for extensible subcommand architecture
- Init creates default config.toml so the TUI works fully out of the box
