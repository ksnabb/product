# `product init` Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add a `product init` subcommand that creates `.product/issues/` and `.product/config.toml` in a git repository, making it ready for the product TUI.

**Architecture:** New `src/init.rs` module with init logic. `clap` derive macros replace manual arg parsing in `main.rs`. Optional subcommand — no subcommand launches TUI (backwards-compatible).

**Tech Stack:** Rust, clap (derive), git2, color-eyre, tempfile (tests)

---

### Task 1: Add clap dependency

**Files:**
- Modify: `Cargo.toml:6-11`

**Step 1: Add clap to dependencies**

In `Cargo.toml`, add clap with the `derive` feature to `[dependencies]`:

```toml
clap = { version = "4", features = ["derive"] }
```

Add it after the existing `color-eyre` line.

**Step 2: Verify it compiles**

Run: `cargo check`
Expected: compiles successfully with no errors

**Step 3: Commit**

```bash
git add Cargo.toml Cargo.lock
git commit -m "deps: add clap with derive feature for CLI subcommands"
```

---

### Task 2: Create init module with tests (TDD)

**Files:**
- Create: `src/init.rs`

**Step 1: Write the failing tests**

Create `src/init.rs` with the test module and four tests, plus a minimal `pub fn init` stub that does nothing (so the module compiles):

```rust
use std::path::Path;

use color_eyre::eyre::WrapErr;

const DEFAULT_CONFIG: &str = r#"[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["high", "medium", "low"]
default = "medium"
"#;

/// Initializes a git repository for use with the product TUI.
/// Creates `.product/issues/` and `.product/config.toml` if they don't exist.
pub fn init(base: &Path) -> color_eyre::Result<()> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: create a temp dir with a git repo inside it.
    fn create_git_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git2::Repository::init(dir.path()).unwrap();
        dir
    }

    #[test]
    fn test_init_creates_structure() {
        let dir = create_git_repo();
        init(dir.path()).unwrap();

        let product_dir = dir.path().join(".product");
        assert!(product_dir.join("issues").is_dir());
        assert!(product_dir.join("config.toml").is_file());

        let config_content = std::fs::read_to_string(product_dir.join("config.toml")).unwrap();
        assert!(config_content.contains("status"));
        assert!(config_content.contains("priority"));
    }

    #[test]
    fn test_init_is_idempotent() {
        let dir = create_git_repo();
        init(dir.path()).unwrap();
        // Running init a second time should succeed without error
        init(dir.path()).unwrap();

        let product_dir = dir.path().join(".product");
        assert!(product_dir.join("issues").is_dir());
        assert!(product_dir.join("config.toml").is_file());
    }

    #[test]
    fn test_init_preserves_existing_config() {
        let dir = create_git_repo();
        let product_dir = dir.path().join(".product");
        std::fs::create_dir_all(&product_dir).unwrap();
        let custom_config = "# my custom config\n";
        std::fs::write(product_dir.join("config.toml"), custom_config).unwrap();

        init(dir.path()).unwrap();

        let content = std::fs::read_to_string(product_dir.join("config.toml")).unwrap();
        assert_eq!(content, custom_config);
    }

    #[test]
    fn test_init_fails_outside_git_repo() {
        let dir = tempfile::tempdir().unwrap();
        let result = init(dir.path());
        assert!(result.is_err());
    }
}
```

**Step 2: Register the module in main.rs**

Add `mod init;` to the module declarations at the top of `src/main.rs` (after `mod history;`).

**Step 3: Run tests to verify they fail**

Run: `cargo test --lib init`
Expected: all 4 tests FAIL (panics from `todo!()`)

**Step 4: Implement the init function**

Replace the `todo!()` stub in `src/init.rs` with the real implementation:

```rust
pub fn init(base: &Path) -> color_eyre::Result<()> {
    let repo = git2::Repository::discover(base)
        .wrap_err_with(|| format!("no git repository found at {}", base.display()))?;

    let workdir = repo
        .workdir()
        .ok_or_else(|| color_eyre::eyre::eyre!("bare repositories are not supported"))?;

    let product_dir = workdir.join(".product");
    let issues_dir = product_dir.join("issues");
    let config_path = product_dir.join("config.toml");

    let mut created_anything = false;

    if !issues_dir.exists() {
        std::fs::create_dir_all(&issues_dir)
            .wrap_err("failed to create .product/issues/ directory")?;
        println!("Created .product/issues/");
        created_anything = true;
    }

    if !config_path.exists() {
        std::fs::write(&config_path, DEFAULT_CONFIG)
            .wrap_err("failed to create .product/config.toml")?;
        println!("Created .product/config.toml");
        created_anything = true;
    }

    if created_anything {
        println!("Initialized product in {}", workdir.display());
    } else {
        println!("Already initialized in {}", workdir.display());
    }

    Ok(())
}
```

**Step 5: Run tests to verify they pass**

Run: `cargo test --lib init`
Expected: all 4 tests PASS

**Step 6: Run clippy**

Run: `cargo clippy`
Expected: no warnings

**Step 7: Commit**

```bash
git add src/init.rs src/main.rs
git commit -m "feat: add init module with tests for product init command"
```

---

### Task 3: Wire up clap CLI and dispatch in main.rs

**Files:**
- Modify: `src/main.rs:1-21`

**Step 1: Replace argument parsing with clap**

Update `src/main.rs`. Add clap imports and CLI structs, replace the manual arg parsing with clap, and dispatch based on the subcommand:

At the top, add:
```rust
use std::path::PathBuf;

use clap::{Parser, Subcommand};
```

Add the CLI structs (before or after the `mod` declarations — after `use` imports):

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

Replace the `main()` function body. The key changes:
1. Parse CLI with `Cli::parse()`
2. If `command` is `Some(Command::Init { path })`, resolve path and call `init::init()`
3. If `command` is `None`, run the existing TUI logic using `cli.path`

```rust
fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();

    match cli.command {
        Some(Command::Init { path }) => {
            let path = path.unwrap_or_else(|| {
                std::env::current_dir().expect("cannot access current directory")
            });
            init::init(&path)
        }
        None => {
            let path = cli.path.unwrap_or_else(|| {
                std::env::current_dir().expect("cannot access current directory")
            });
            run_tui(path)
        }
    }
}
```

Extract the existing TUI setup into a `run_tui(path: PathBuf)` function containing everything from the old `main()` after the path resolution (lines 23-50 of the current main.rs):

```rust
fn run_tui(path: PathBuf) -> color_eyre::Result<()> {
    let entries = git::get_repo_entries(&path)?;
    let config = config::load_config(&path);
    let mut issues = issues::get_issues(&path);

    if let Some(status_field) = config.issue_fields.iter().find(|f| f.name == "status") {
        issues::sort_issues_by_field(&mut issues, "status", &status_field.values);
    }
    if let Some(priority_field) = config.issue_fields.iter().find(|f| f.name == "priority") {
        issues::sort_issues_by_field(&mut issues, "priority", &priority_field.values);
    }

    let mut commits = history::get_commits(&path).unwrap_or_default();
    history::compute_graph(&mut commits);

    let mut terminal = ratatui::init();
    let mut app = App::new(entries, path, issues, commits, config);

    let result = run(&mut terminal, &mut app);

    ratatui::restore();

    result
}
```

Remove the old `use std::time::Duration;` import from the top — move it into the `run()` function or keep it at the top (it's still needed by `run()`).

**Step 2: Verify it compiles**

Run: `cargo check`
Expected: compiles with no errors

**Step 3: Run all tests**

Run: `cargo test`
Expected: all tests pass (init tests + existing tests)

**Step 4: Run clippy**

Run: `cargo clippy`
Expected: no warnings

**Step 5: Commit**

```bash
git add src/main.rs
git commit -m "feat: wire up clap CLI with init subcommand dispatch"
```

---

### Task 4: Manual smoke test and final cleanup

**Step 1: Test `product init` in this repo**

Run: `cargo run -- init`
Expected: prints "Already initialized" since this repo already has `.product/`

**Step 2: Test TUI still works**

Run: `cargo run` (briefly — press `q` to quit)
Expected: TUI launches as before

**Step 3: Test help output**

Run: `cargo run -- --help`
Expected: shows help with `init` subcommand listed

Run: `cargo run -- init --help`
Expected: shows help for the init subcommand

**Step 4: Run full test suite + clippy**

Run: `cargo test && cargo clippy`
Expected: all pass, no warnings

**Step 5: Update issue status**

Update `.product/issues/add-product-init-command.md` front matter to `status: done`.

**Step 6: Commit**

```bash
git add .product/issues/add-product-init-command.md
git commit -m "chore: mark product init issue as done"
```
