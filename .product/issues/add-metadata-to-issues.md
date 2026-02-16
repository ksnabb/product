---
status: done
priority: high
effort: medium
---
# Add configurable metadata fields to issues

## Context

Issues are stored as markdown files in `.product/issues/` and currently have no metadata beyond the title (extracted from the first `#` heading). The `Issue` struct in `src/issues.rs:4` holds only `title` and `path`. The Issues tab in the TUI (`src/ui.rs:287`) displays a single "Title" column.

There is no way to track an issue's state (triage, planned, in progress, done), priority, assignee, or any other structured information. This limits the usefulness of the issue system — users cannot filter or sort by status, and there is no at-a-glance view of what's being worked on.

## Requirements

- Support metadata in issue markdown files using a YAML front matter block (delimited by `---`) at the top of the file, before the `#` title heading
- Metadata fields must be configurable per project via a `.product/config.toml` (or similar) file that defines which fields exist, their allowed values, and defaults
- At minimum, support a `status` field with configurable values (e.g., `triage`, `planned`, `in-progress`, `done`), with a sensible default (e.g., `triage`) when omitted
- Parse metadata from issue files into the `Issue` struct as a `HashMap<String, String>` (or similar flexible structure) so arbitrary fields work without code changes
- Display metadata columns in the Issues tab table — at minimum show the `status` field alongside the title
- Issues without front matter should continue to work — treat missing metadata as defaults
- The writing-issues skill (`.claude/skills/writing-issues/SKILL.md`) must be updated to document the front matter format and how to configure metadata fields

### Example issue with metadata

```markdown
---
status: planned
priority: high
---
# Add branch switching tab

## Context
...
```

### Example project config

```toml
# .product/config.toml

[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["low", "medium", "high"]
default = "medium"
```

## Technical Notes

- Use the `serde_yaml` crate (or `serde` with a lightweight YAML parser) to parse front matter. Alternatively, a simple hand-rolled parser for the `---` delimited block could avoid adding a dependency — the front matter format is just `key: value` pairs.
- The config file could use `toml` (already common in Rust ecosystems) parsed with the `toml` crate.
- In `src/issues.rs`, `get_issues` currently reads the full file content and takes line 1 as the title. This needs to detect `---` on line 1, find the closing `---`, parse the YAML block as metadata, and then find the `#` title from the remaining content.
- In `src/ui.rs`, `render_issues_list` needs additional columns based on the configured fields. Column widths should adapt (e.g., fixed width for status, remaining space for title).
- Consider sorting issues by status order (matching the configured values list) as the default sort, with filename as tiebreaker.

## Acceptance Criteria

- Issues with YAML front matter have their metadata parsed and stored in the `Issue` struct
- Issues without front matter still load correctly with default values
- The Issues tab shows a "Status" column (and any other configured fields)
- A `.product/config.toml` file controls which metadata fields exist and their allowed values
- `cargo test` passes with tests covering: front matter parsing, missing front matter defaults, config loading, and rendering with metadata columns
- The writing-issues skill documentation is updated
