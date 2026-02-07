# File Viewer Design

## Overview

Add read-only file content viewing to the Files tab. When the user presses right arrow on a text file, the file content is displayed in a scrollable viewer. Binary files are ignored (no action on keypress).

## Behavior

### File List Mode (viewing_file is None)

- Right arrow on a directory → navigate into it (unchanged)
- Right arrow on a text file → open file viewer
- Right arrow on a binary file → nothing
- Up/Down → navigate the file list (unchanged)
- Left arrow → navigate to parent directory (unchanged)

### File Viewer Mode (viewing_file is Some)

- Up/Down → scroll file content
- Left arrow → close viewer, return to file list
- Right arrow → nothing

### Status Bar Hints

- File list: `↑↓: navigate  →: open  ←: back  Tab: issues  Esc: quit`
- File viewer: `↑↓: scroll  ←: back  Esc: quit`

## Binary Detection

Read the first 8KB of the file. If any null byte (`\0`) is found, treat it as binary and ignore the keypress.

## Implementation

### src/git.rs

Add `read_file_content(path: &Path) -> color_eyre::Result<Option<String>>`:
- Read first 8KB, check for null bytes
- If binary, return `Ok(None)`
- If text, read full file and return `Ok(Some(content))`

### src/ui.rs

Add fields to `App`:
- `viewing_file: Option<String>` — file content
- `viewing_file_name: Option<String>` — filename for title
- `file_scroll: u16` — scroll position

Add methods:
- `open_file()` — read selected file, store content if text
- `close_file()` — clear viewing_file fields

Add rendering:
- `render_file_detail()` — Paragraph widget with scroll, filename in block title
- Update `render_files()` to dispatch to detail view when viewing

Update status bar hints for file viewer mode.

### src/main.rs

Update key handling for `Tab::Files`:
- Right arrow: if viewing file do nothing, else open file or navigate into directory
- Left arrow: if viewing file close it, else navigate up
- Up/Down: if viewing file scroll, else navigate list

## Testing

In `src/git.rs` tests:
- `read_file_content` returns `Some(content)` for text files
- `read_file_content` returns `None` for binary files (containing null bytes)
- `read_file_content` handles nonexistent files gracefully
