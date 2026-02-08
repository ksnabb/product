---
name: writing-issues
description: Use when creating, editing, or managing project issues — ensures issues are stored correctly and contain enough context for an AI agent to work on them independently
---

# Writing Issues

## Overview

Issues track planned work, bugs, features, and improvements for this project. They live as markdown files in `.projects/issues/` and serve as self-contained task descriptions that an AI agent can pick up and execute without further clarification.

## File Location and Naming

- **Directory:** `.projects/issues/`
- **Format:** Markdown (`.md`)
- **Naming:** Use kebab-case descriptive names: `add-branch-switching.md`, `fix-scroll-overflow.md`, `refactor-git-data-loading.md`
- **No numbering prefix.** File names are the identifier.

## Issue Structure

Every issue file follows this structure:

```markdown
# Short descriptive title of the issue

## Context

Why this issue exists. What is the current state? What problem does it solve or what value does it add? Link to relevant files or code areas.

## Requirements

Concrete, verifiable requirements. What must be true when this issue is done?

- Requirement 1
- Requirement 2
- ...

## Technical Notes (optional)

Implementation hints, constraints, or pointers to relevant code. Not a full design — just enough to orient someone unfamiliar with the codebase.

## Acceptance Criteria (optional)

How to verify the work is complete. Tests to write, behaviors to check, edge cases to consider.
```

## Metadata (Front Matter)

Issues support optional YAML front matter for structured metadata. Front matter is placed at the top of the file, before the `#` title, delimited by `---`:

```markdown
---
status: planned
priority: high
---
# Issue title here

## Context
...
```

### Available fields

Metadata fields are configured per project in `.projects/config.toml`:

```toml
[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["low", "medium", "high"]
default = "medium"
```

Each field definition specifies:
- `name`: The field key used in front matter
- `values`: Allowed values (used for sorting and validation)
- `default`: Value displayed when the field is omitted from an issue

### Rules for front matter

1. **Front matter is optional.** Issues without front matter work fine — defaults from the config are used for display.
2. **Place front matter before the title.** The `---` block must be the very first thing in the file.
3. **Use simple `key: value` format.** One field per line, no nested structures.
4. **Always include `status`.** When creating a new issue, set `status: triage` (or omit it to get the default).

### Rules

1. **The first line is the title.** It must be a `#` heading and should read like a commit message subject: imperative mood, concise, under 80 characters. Examples:
   - `# Add branch switching tab`
   - `# Fix panic when repository has no commits`
   - `# Refactor commit loading to support pagination`

2. **Context section is mandatory.** An AI agent needs to understand *why* this work matters and *where* it fits in the codebase. Be specific — name files, functions, data structures.

3. **Requirements section is mandatory.** List concrete outcomes. Vague descriptions like "improve performance" are not actionable. Instead: "Reduce initial load time for repositories with >10k commits by loading only the first 100 commits on startup."

4. **Write for an agent that has never seen the codebase.** Assume the reader can explore the code but doesn't know the architecture. Mention which files are relevant, what patterns to follow, and what constraints exist.

5. **One issue per file.** Don't combine unrelated work. If two things are independent, make two issues.

6. **Keep issues focused.** A good issue can be completed in a single working session. If it's too large, break it into smaller issues.

## Examples

### Good issue

```markdown
---
status: planned
priority: medium
---
# Add stash list to the TUI

## Context

The TUI currently shows commits (Log tab) and files (Files tab). Git stashes are not visible anywhere. Users who work with stashes need to switch to the terminal to view them.

The TUI uses `ratatui` for rendering and `git2` for git operations. See `src/ui.rs` for tab rendering and `src/git.rs` for data loading. New tabs follow the interaction model defined in `.claude/skills/tui-interaction-model/SKILL.md`.

## Requirements

- Add a "Stashes" tab after the existing tabs
- List all stashes showing: index, message, and relative timestamp
- Opening a stash (Right/Enter) shows the diff of that stash
- Follow the existing TUI interaction model (see skill file)
- Load stash data in `src/git.rs` alongside existing git data

## Technical Notes

- `git2::Repository::stash_foreach` iterates stashes
- Each stash is a commit — use `repo.find_commit(oid)` to get the message and timestamp
- For the diff, compare the stash commit against its parent

## Acceptance Criteria

- `cargo test` passes with new tests for stash loading
- Stash tab appears and cycles correctly with Tab key
- Empty state handled (show "No stashes" when list is empty)
```

### Bad issue (too vague)

```markdown
# Make the UI better

Add some improvements to make things look nicer and work better.
```

This gives an agent nothing to work with — no specific files, no concrete requirements, no way to know when it's done.

## Managing Issues

- **Creating:** Write a new `.md` file in `.projects/issues/`
- **Completing:** Delete the issue file when the work is done and merged
- **Updating:** Edit the file directly if requirements change
- **Referencing:** Use the filename when discussing issues (e.g., "see `add-stash-list.md`")
