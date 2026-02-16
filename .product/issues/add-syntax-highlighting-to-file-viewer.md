---
status: triage
priority: medium
effort: medium
---
# Add syntax highlighting to the file viewer in the Files tab

## Context

When opening a file in the Files tab (Right/Enter on a non-directory entry), the file content is displayed as plain monochrome text via `render_file_detail` in `src/ui.rs` (line 298). The function reads the content from `app.viewing_file` (a plain `String` loaded by `git::read_file_content` in `src/git.rs`) and renders it as a `Paragraph` widget with no styling applied to the text itself.

Adding syntax highlighting would make the file viewer significantly more useful — recognizing code structure at a glance, distinguishing keywords from identifiers, and seeing string literals vs. comments.

## Requirements

- Syntax-highlight file content in the file viewer based on the file extension
- Support common languages used in this project and typical git repos (at minimum: Rust, Markdown, TOML, JSON, YAML, Python, JavaScript/TypeScript, shell scripts)
- Fall back to plain text (no highlighting) for unrecognized file types
- Preserve the existing scrolling behavior (`app.file_scroll`)
- Line numbers should be displayed in the gutter alongside the highlighted code
- Highlighting must not break or slow down rendering for large files (1000+ lines)

## Technical Notes

- The [`syntect`](https://crates.io/crates/syntect) crate is the standard choice for syntax highlighting in Rust terminal applications. It bundles Sublime Text syntax definitions and themes.
- `syntect` produces styled spans that can be mapped to `ratatui::text::Span` with appropriate `Style` colors.
- The file name is already available in `app.viewing_file_name` — use the extension to select the syntax definition.
- `render_file_detail` in `src/ui.rs:298-313` is the function to modify. Instead of passing a plain `&str` to `Paragraph`, build a `Vec<Line>` of styled spans.
- Consider picking a theme that works well on dark terminal backgrounds (e.g. `base16-eighties.dark` or `Monokai Extended`).
- `syntect` bundles default syntax sets and themes — `SyntaxSet::load_defaults_newlines()` and `ThemeSet::load_defaults()` provide good out-of-the-box coverage without shipping extra files.

## Acceptance Criteria

- Opening a `.rs` file shows Rust keywords, strings, and comments in distinct colors
- Opening a `.md` file shows headings and links styled differently from body text
- Opening a file with an unknown extension renders as plain text without errors
- `cargo test` passes — existing tests remain green
- Scrolling still works correctly with highlighted content
- Line numbers appear in a distinct style (e.g. dimmed) to the left of each line
