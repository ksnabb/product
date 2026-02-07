---
name: tui-interaction-model
description: Use when implementing or modifying keyboard handling, adding new tabs/sections, or changing navigation in the Rust TUI application — ensures consistent interaction patterns across all views
---

# TUI Interaction Model

## Overview

All sections (tabs) in the TUI follow one interaction model. No per-tab special keys. Consistency means a user who learns one tab already knows every tab.

## The Rules

### Global Keys (always active, regardless of tab or view)

| Key | Action |
|-----|--------|
| `q` | Quit the application (TUI convention) |
| `Esc` | Go back one layer: detail → list. At top-level list view, quit. |
| `Tab` | Switch to next section (tab) — **only when NOT in a detail view** |

**`q` always quits**, from any view state.

**`Esc` is layered** — it closes the current detail view first. It only quits when already at the top-level list view. This matches how `Esc` works in most UIs (dismiss/cancel/go back).

**`Tab` is the ONLY section-switching key.** Do NOT add number keys, `Ctrl+Tab`, or shortcuts.

### Within-Section Keys

| Key | List view | Detail view |
|-----|-----------|-------------|
| `Up` | Move selection up | Scroll content up (one line) |
| `Down` | Move selection down | Scroll content down (one line) |
| `Right` / `Enter` | Open/enter selected item | — (no action) |
| `Left` | Navigate up in hierarchy (if applicable) | Close detail, return to list |
| `PageUp` | — (no action) | Scroll content up (one page) |
| `PageDown` | — (no action) | Scroll content down (one page) |

**`Right` and `Enter` both open items.** `Right` fits the spatial metaphor (drill right, back left). `Enter` is the universal "confirm/select" key. Both are supported for discoverability.

**`Left` closes detail views**, same as `Esc`. Both are available so users can use whichever feels natural.

**Do NOT add:**
- `j`/`k` for up/down (vim bindings)
- `Backspace` for back
- `h`/`l` for left/right
- `Home`/`End` for jump-to-start/end

### Two View States Per Section

Every section has exactly two states:

1. **List view** — browsing items with a selection cursor
2. **Detail view** — viewing a single item's content

`Right`/`Enter` opens a detail view. `Left`/`Esc` closes it. This is universal.

## Adding a New Tab Checklist

When adding a new tab/section:

1. Add the variant to the `Tab` enum
2. Update `switch_tab()` to include the new variant in the cycle
3. Add a `viewing_*: Option<T>` field for the detail view state
4. Add a `*_scroll: u16` field for detail view scrolling
5. Add a `*_table_state: TableState` field for list selection
6. Guard `Tab` key switching: add `&& app.viewing_*.is_none()` to the Tab key handler
7. Add match arms for `Up`, `Down`, `Right`, `Enter`, `Left`, `Esc`, `PageUp`, `PageDown` following the exact pattern of existing tabs
8. Add a status bar hint following the existing format
9. Do NOT introduce any new key bindings beyond those listed above

## Match Arm Pattern

Every tab's key handling follows this exact structure:

```rust
KeyCode::Char('q') => app.should_quit = true,

KeyCode::Esc => {
    // Layered: close detail first, quit only at top level
    match &app.current_tab {
        // ... each tab checks for open detail view ...
        Tab::NewTab if app.viewing_detail.is_some() => app.close_detail(),
        // ... fallthrough: quit if nothing to close ...
        _ => app.should_quit = true,
    }
}

KeyCode::Up => match &app.current_tab {
    // ... existing tabs ...
    Tab::NewTab if app.viewing_detail.is_some() => {
        app.detail_scroll = app.detail_scroll.saturating_sub(1);
    }
    Tab::NewTab => app.new_tab_table_state.select_previous(),
},

KeyCode::Down => match &app.current_tab {
    // ... existing tabs ...
    Tab::NewTab if app.viewing_detail.is_some() => {
        app.detail_scroll = app.detail_scroll.saturating_add(1);
    }
    Tab::NewTab => app.new_tab_table_state.select_next(),
},

KeyCode::Right | KeyCode::Enter => match &app.current_tab {
    // ... existing tabs ...
    Tab::NewTab if app.viewing_detail.is_none() => {
        let _ = app.open_detail();
    }
    _ => {}
},

KeyCode::Left => match &app.current_tab {
    // ... existing tabs ...
    Tab::NewTab if app.viewing_detail.is_some() => app.close_detail(),
    _ => {}
},

KeyCode::PageUp => match &app.current_tab {
    // ... existing tabs ...
    Tab::NewTab if app.viewing_detail.is_some() => {
        app.detail_scroll = app.detail_scroll.saturating_sub(page_height);
    }
    _ => {}
},

KeyCode::PageDown => match &app.current_tab {
    // ... existing tabs ...
    Tab::NewTab if app.viewing_detail.is_some() => {
        app.detail_scroll = app.detail_scroll.saturating_add(page_height);
    }
    _ => {}
},
```

No deviations. Copy the pattern exactly.

## Status Bar Format

Each view state shows available keys:

- **List view:** `↑↓: navigate  →/Enter: open  ←: back  Tab: [next tab]  q: quit`
- **Detail view:** `↑↓: scroll  PgUp/PgDn: page  ←/Esc: back  q: quit`

Omit `←: back` in list view if there is no parent hierarchy to navigate up to.

## Aligning Existing Code

When modifying key handling, also update any existing bindings to match this model. For example, change a flat `Esc => quit` into the layered `Esc` behavior described above.

## Common Mistakes

| Mistake | Why it's wrong |
|---------|---------------|
| Making `Esc` always quit | `Esc` should close detail view first — users expect "go back" |
| Forgetting `Enter` as open alias | Most intuitive "select" key — omitting it hurts discoverability |
| Adding vim-style `j`/`k`/`h`/`l` | Arrow keys only within sections |
| Forgetting the Tab guard | User would lose their detail view context on tab switch |
| Omitting `PageUp`/`PageDown` in detail views | Scrolling long content one line at a time is tedious |
| Adding new per-tab key bindings | All tabs share the same keys — no exceptions |
