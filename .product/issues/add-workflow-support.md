---
status: triage
priority: high
effort: large
---
# Add workflow support with bash script execution from the TUI

## Context

The project currently has no way to run project-defined tasks like builds, tests, or deployments from within the TUI. Users must switch to a separate terminal for these operations.

GitHub Actions provides a model where workflows are defined as files in a repository and triggered on events. This issue introduces a simpler starting point: user-defined bash scripts in `.product/workflows/` that can be executed from the TUI. Future iterations will add environment setup (similar to GitHub Actions' container/env configuration) and event-based triggers (e.g., run a workflow when a file changes or a commit is made).

The TUI is built with `ratatui` in `src/ui.rs`, with tabs defined by the `Tab` enum. The event loop in `src/main.rs` handles keyboard input and filesystem watcher signals. The existing pattern for adding new functionality is: add a data-loading module, a `Tab` variant, table state in `App`, and a render function.

## Requirements

### Workflow definition

- Workflows are executable bash scripts placed in `.product/workflows/` (e.g., `.product/workflows/build.sh`, `.product/workflows/test.sh`)
- Each script is a standalone workflow — the filename (without `.sh`) is the workflow name displayed in the TUI
- No special format required beyond being a valid bash script; users write plain shell scripts
- Scripts are executed with `bash <script>` from the repository root as the working directory

### TUI integration

- Add a "Workflows" tab to the TUI after the existing tabs
- The workflows tab lists all `.sh` files found in `.product/workflows/`
- For each workflow, show: name (derived from filename), and file size or last-modified date
- Pressing Enter/Right on a selected workflow executes it
- During execution, show workflow output in a detail view (streaming or after completion)
- Show execution result: success (exit code 0) or failure (non-zero exit code)
- Handle the empty state: show "No workflows" when `.product/workflows/` has no scripts or doesn't exist

### Execution model

- Run the script as a child process (`std::process::Command`) with the repo root as the working directory
- Capture both stdout and stderr
- Show a visual indicator while a workflow is running (e.g., a spinner or "Running..." status)
- Allow the user to dismiss the output view and return to the workflow list after execution completes
- Only one workflow runs at a time (no parallel execution for the initial implementation)

## Technical Notes

- Use `std::process::Command::new("bash").arg(&script_path).current_dir(&repo_path)` to execute scripts
- For output capture, `.output()` blocks until completion — this is acceptable for the first iteration. A future improvement could use `.spawn()` with async stdout/stderr reading for streaming output
- The TUI will need to handle the blocking execution gracefully — either suspend the TUI during execution (like the existing `$EDITOR` pattern in `main.rs`) or run the process in a background thread with output sent via the existing mpsc channel pattern used by `watcher.rs`
- Add a new module `src/workflows.rs` for listing workflow scripts and managing execution
- Follow the existing tab pattern: add `Tab::Workflows`, `workflows: Vec<Workflow>`, `workflows_table_state: TableState`, and `viewing_workflow_output: Option<String>` to the `App` struct
- The filesystem watcher in `src/watcher.rs` could be extended to detect changes in `.product/workflows/` and send a refresh signal

## Future Extensions (not in scope for this issue)

- Event-based triggers: run workflows automatically on filesystem changes, git events, or issue transitions
- Environment setup: define environment variables, required tools, or container settings per workflow
- Workflow metadata: add a header comment format or companion TOML file for descriptions, triggers, and configuration
- Execution history: persist past run results with timestamps and output logs
- Parallel execution and dependency chains between workflows

## Acceptance Criteria

- `cargo test` passes with new tests for workflow listing
- A `.product/workflows/` directory with `.sh` files is listed in the Workflows tab
- Selecting a workflow and pressing Enter executes it and displays the output
- Exit code is shown (success/failure indication)
- Empty state handled when no workflows exist
- Tab cycling includes the new Workflows tab
