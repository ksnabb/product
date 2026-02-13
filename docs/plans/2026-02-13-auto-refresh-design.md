# Auto-refresh views on filesystem/git changes

## Summary

Add automatic data reloading to the TUI when filesystem or git repository changes are detected. A background thread watches the repo directory using the `notify` crate and signals the main event loop over an `std::sync::mpsc` channel.

## Architecture

### New module: `src/watcher.rs`

Spawns a background thread running `notify::RecommendedWatcher` on the repo directory (recursive). Filesystem events are classified by path and debounced (500ms quiet period). Signals are sent via `std::sync::mpsc::Sender<RefreshSignal>`.

### RefreshSignal enum

```rust
enum RefreshSignal {
    Files,
    Issues,
    History,
}
```

### Event classification

| Path pattern | Signal(s) |
|---|---|
| `.product/issues/**` | `Issues` |
| `.git/refs/**`, `.git/HEAD` | `History` + `Files` |
| Non-`.git` paths | `Files` |
| `.git/objects/**`, `.git/index.lock`, other `.git` internals | Ignored |

### Main event loop integration

Add non-blocking `try_recv()` before keyboard handling in the existing `run()` loop. On signal, reload the relevant data:

- `Files` → re-call `git::get_repo_entries_at()` for current directory
- `Issues` → re-call `issues::get_issues()` + re-sort by config
- `History` → re-call `history::get_commits()` + `history::compute_graph()`

### Debouncing

The watcher thread collects events and waits for a 500ms quiet period before sending signals. This handles editor save patterns (temp file + rename) and large git operations (checkout, rebase) that touch many files at once.

### State preservation

On refresh, selection indices are clamped to new list lengths. Detail views (viewing file/issue/commit) remain open.

### Error handling

- Reload failures are silently ignored (stale data is better than a crash)
- If the watcher thread panics, `try_recv()` returns `Disconnected` which is ignored — TUI continues without auto-refresh

## Dependencies

- Add `notify = "7"` to `Cargo.toml`

## Testing

- Unit tests for event classification logic (path → RefreshSignal mapping)
- Watcher thread is kept thin; debounce/classification logic is testable in isolation
- Integration testing of actual filesystem watching is skipped (non-deterministic timing)
