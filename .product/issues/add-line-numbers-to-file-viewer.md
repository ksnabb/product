---
status: triage
priority: low
effort: small
---
# Add line numbers to the file viewer

## Context

The TUI has a file viewer that opens when selecting a file in the Files tab. The viewer is rendered by `render_file_detail` in `src/ui.rs` (line 298). Currently, file content is displayed as a plain `Paragraph` widget with no line numbers. When viewing code files, line numbers are essential for orientation and discussion.

The file content is stored as a `String` in `App::viewing_file` (`src/ui.rs:29`) and loaded via `git::read_file_content` in `src/git.rs:167`. The viewer already supports vertical scrolling via `app.file_scroll`.

## Requirements

- Display line numbers in the left gutter when viewing a file
- Line numbers should be right-aligned and visually distinct from file content (e.g., dimmed or different color)
- Line numbers must remain correct when scrolling — the first visible line should show its actual line number, not always start at 1
- Line number gutter width should adapt to the total number of lines (e.g., 3 characters wide for files under 1000 lines)
- Scrolling behavior (Up/Down/PgUp/PgDn) must continue to work correctly

## Technical Notes

- The simplest approach is to prepend line numbers to each line when building the `Paragraph` content, using `ratatui::text::Line` and `Span` for styling
- Use `Style::default().fg(Color::DarkGray)` or similar for line number spans to distinguish them from code content
- The line number gutter width can be calculated as: `(total_lines as f64).log10().floor() as usize + 1`
- Since scrolling is handled by `Paragraph::scroll()`, line numbers prepended to each line will scroll naturally with the content

## Acceptance Criteria

- Line numbers appear in the file viewer for all text files
- Line numbers are visually distinct from file content
- Scrolling still works and line numbers stay correct
- `cargo test` passes
