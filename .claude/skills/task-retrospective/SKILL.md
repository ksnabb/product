---
name: task-retrospective
description: Use when a task, feature, or bugfix is finished and ready to commit — triggers reflection on what worked and what didn't, stores retrospective in docs/, and periodically synthesizes learnings into skill and context improvements
---

# Task Retrospective

## Overview

After completing any non-trivial task, write a short retrospective documenting what worked and what didn't. Store it in `docs/retrospectives/`. Every ~10 retrospectives, synthesize patterns and update skills and project context (CLAUDE.md, MEMORY.md) to make future AI-assisted work more efficient.

## When to Use

- After finishing implementation of a feature, bugfix, or refactor
- After completing a plan's tasks
- After resolving a debugging session
- When the user says a task is "done" or "finished"

**Do NOT use for:**
- Trivial one-line fixes (typos, formatting)
- Pure research/exploration with no implementation
- Mid-task — wait until the task is actually complete

## The Retrospective Document

Create a markdown file in `docs/retrospectives/` named with date and task summary:

```
docs/retrospectives/YYYY-MM-DD-short-task-description.md
```

### Template

```markdown
# Retrospective: [Task Title]

**Date:** YYYY-MM-DD
**Task:** Brief description of what was implemented

## What Worked

- [Specific thing that went well and WHY]
- [Tool, pattern, or approach that was effective]
- [Decision that saved time or prevented issues]

## What Didn't Work

- [Specific problem encountered and what caused it]
- [Approach that was tried and abandoned — why it failed]
- [Friction point or confusion — what made it hard]

## Key Learnings

- [Concrete takeaway that would help with future similar tasks]
- [Pattern discovered or confirmed]

## Suggestions for Improvement

- [Specific change to skills, CLAUDE.md, or workflow that would help]
- [Tool or pattern that should be documented]
```

### Guidelines

- **Be specific, not generic.** "cargo clippy caught an edition 2024 let-chain issue" is useful. "Linting helped" is not.
- **Focus on what's actionable.** Each learning should suggest a concrete improvement.
- **Keep it short.** 10-20 bullet points total. This is a quick reflection, not a report.
- **Include failures.** Failed approaches are the most valuable learnings.

## The Synthesis Cycle

After approximately 10 retrospectives accumulate in `docs/retrospectives/`, perform a synthesis:

### Step 1: Read All Unsynthesized Retrospectives

Check `docs/retrospectives/` for files not yet covered by a previous synthesis.

### Step 2: Identify Patterns

Look for:
- **Recurring successes** — approaches that consistently work well
- **Recurring friction** — problems that keep coming up
- **Gaps** — situations where existing skills or context failed to help
- **Contradictions** — where one retrospective's "what worked" conflicts with another's "what didn't"

### Step 3: Write Synthesis Document

Create `docs/retrospectives/synthesis/YYYY-MM-DD-synthesis.md`:

```markdown
# Retrospective Synthesis

**Date:** YYYY-MM-DD
**Covers retrospectives:** [list of files synthesized]

## Recurring Patterns

### What Consistently Works
- [Pattern with evidence from multiple retrospectives]

### What Consistently Fails
- [Pattern with evidence from multiple retrospectives]

## Recommended Changes

### Skills to Update
- [Skill name]: [specific change and why]

### CLAUDE.md Updates
- [Section]: [what to add/modify and why]

### MEMORY.md Updates
- [What to add/modify and why]

### New Skills Needed
- [Skill idea]: [what it would address]
```

### Step 4: Apply Changes

After writing the synthesis, actually make the recommended changes:

1. **Update CLAUDE.md** with new architectural decisions, patterns, or conventions discovered
2. **Update MEMORY.md** with new project learnings
3. **Update or create skills** if patterns are broadly reusable
4. **Delete or archive** retrospectives that have been fully synthesized (move to `docs/retrospectives/archive/`)

## Counting Retrospectives

Before writing a new retrospective, count existing unsynthesized files:

```
docs/retrospectives/*.md  (excluding synthesis/ and archive/ subdirectories)
```

If count >= 10, trigger synthesis BEFORE writing the new retrospective.

## Common Mistakes

| Mistake | Fix |
|---------|-----|
| Writing vague retrospectives ("it went well") | Include specific details: what tool, what command, what error |
| Skipping "What Didn't Work" | Failed approaches are the most valuable part — always include them |
| Never doing synthesis | Check count every time — synthesis is where the real value lives |
| Making synthesis changes without evidence | Every change must cite specific retrospectives |
| Writing retrospectives for trivial tasks | Only for non-trivial work — don't create noise |

## Red Flags — You're Skipping the Retrospective

- "The task was straightforward, nothing to reflect on" — Even smooth tasks reveal what works well
- "I'll do it next time" — Do it now, it takes 2 minutes
- "The retrospective would just repeat the last one" — That repetition IS the signal for synthesis
- "No time for retrospective" — A 2-minute reflection saves hours of repeated mistakes

## Quick Reference

| Action | When | Where |
|--------|------|-------|
| Write retrospective | After each non-trivial task | `docs/retrospectives/YYYY-MM-DD-description.md` |
| Count unsynthesized | Before each new retrospective | `docs/retrospectives/*.md` |
| Run synthesis | When count >= 10 | `docs/retrospectives/synthesis/YYYY-MM-DD-synthesis.md` |
| Apply changes | After synthesis | CLAUDE.md, MEMORY.md, skills |
| Archive | After synthesis applied | Move to `docs/retrospectives/archive/` |
