# projects

A terminal user interface (TUI) for viewing git repositories, similar to browsing a repository on GitHub.

## Features

- Browse committed files in the repository root
- See the last commit message and relative date for each file/directory
- Directories are sorted before files, just like on GitHub

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (edition 2024)
- A C compiler (`cc`) — required to build the `libgit2` and `libssh2` native dependencies

On macOS, Xcode Command Line Tools provides the C compiler:

```sh
xcode-select --install
```

## Build

```sh
cargo build
```

For an optimized release build:

```sh
cargo build --release
```

## Run

From inside any git repository:

```sh
cargo run
```

Or point it at a specific path:

```sh
cargo run -- /path/to/repo
```

Press **q** or **Esc** to quit.

## Run Tests

```sh
cargo test
```

## Project Structure

```
src/
  main.rs   — Entry point, terminal setup, event loop
  git.rs    — Git data retrieval using libgit2
  ui.rs     — TUI rendering using ratatui
```
