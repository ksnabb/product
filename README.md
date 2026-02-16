# product

A terminal UI for browsing git repositories — view files, track issues, and explore commit history, all from your terminal.

## Features

- **File browser** — Navigate your repository's committed files and directories with last commit messages and dates, similar to GitHub's file view
- **Issue tracker** — Manage project issues as markdown files stored directly in your repository
- **Commit history** — Browse the git log with a visual commit graph
- **Editor integration** — When `$EDITOR` is set, open files and issues directly in your editor
- **Auto-refresh** — Views update automatically when files change on disk

## Installation

Requires [Rust](https://www.rust-lang.org/tools/install) and a C compiler.

On macOS, install Xcode Command Line Tools if you haven't already:

```sh
xcode-select --install
```

Build and install:

```sh
cargo install --path .
```

## Getting started

### Initialize a repository

Run `product init` inside any git repository to set up the required directory structure:

```sh
cd /path/to/your/repo
product init
```

This creates:
- `.product/config.toml` — project configuration (with the project name auto-detected from the folder name)
- `.product/issues/` — directory where your issues will live

### Launch the TUI

Run `product` inside a git repository to open the terminal UI:

```sh
product
```

Or point it at a specific repository:

```sh
product /path/to/repo
```

## Navigation

| Key              | Action                                      |
|------------------|---------------------------------------------|
| **Tab**          | Switch between Files, Issues, and History   |
| **Up / Down**    | Move through lists, scroll in detail views  |
| **Right / Enter**| Open a file, directory, issue, or commit    |
| **Left**         | Go back (close detail view, navigate up)    |
| **PageUp / PageDown** | Scroll detail views by page            |
| **Esc**          | Close detail view, or quit                  |
| **q**            | Quit                                        |

When `$EDITOR` is set, pressing **Enter** on a file or issue opens it in your editor instead of the inline viewer.

## Issues

Issues are markdown files stored in `.product/issues/` inside your repository. Each file represents one issue.

### Creating an issue

Create a new markdown file in `.product/issues/`:

```markdown
---
status: triage
priority: high
---
# Fix login timeout

## Context

Users are experiencing timeouts when logging in during peak hours.
```

The YAML front matter at the top holds metadata. The first `#` heading is used as the issue title in the list view.

### Metadata fields

Issues support the following metadata fields by default:

| Field      | Values                                     | Default  |
|------------|--------------------------------------------|----------|
| `status`   | `triage`, `planned`, `in-progress`, `done` | `triage` |
| `priority` | `high`, `medium`, `low`                    | `medium` |

Issues without front matter default to `status: triage` and `priority: medium`.

## Configuration

Project configuration lives in `.product/config.toml` at the root of your repository.

Example configuration:

```toml
name = "my-project"

[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["high", "medium", "low"]
default = "medium"
```

### Project name

The `name` field sets the project name displayed in the TUI tab bar. When you run `product init`, it is automatically set to the repository's folder name.

To configure the project name for an existing repository, add or edit the `name` field at the top of `.product/config.toml`:

```toml
name = "my-project"
```

If no name is configured, the repository's folder name is used as a fallback.

### Issue metadata fields

The `[[issue_fields]]` entries control which metadata fields are available for issues and their allowed values. You can customize the allowed values or add new metadata fields by editing this file.

## Development

```sh
cargo build          # Debug build
cargo test           # Run tests
cargo clippy         # Lint
cargo build --release # Release build
```
