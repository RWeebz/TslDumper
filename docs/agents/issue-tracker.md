# Issue Tracker

Issues and PRDs for this repo live as local markdown files under `.scratch/`.

## Conventions

- Use one directory per feature or fix: `.scratch/<feature-slug>/`.
- Store the PRD at `.scratch/<feature-slug>/prd.md`.
- Store implementation issues individually under `.scratch/<feature-slug>/issues/<NN>-<slug>.md`, numbered from `01`.
- Record triage state in YAML frontmatter using `labels` and `status`.
- An issue may mirror its state in a `**Status:**` line for readability.
- Append conversation history under a `## Comments` heading when needed.
- Treat `ready-for-agent` as fully specified and ready for an AFK agent.

## Frontmatter

Use this shape for local issues and PRDs:

```yaml
---
title: Short title
labels:
  - ready-for-agent
status: ready-for-agent
---
```

## Publishing and Fetching

When a skill says to publish to the issue tracker, create or update the appropriate markdown file under `.scratch/<feature-slug>/`.

When a skill says to fetch a ticket, read the referenced markdown file. The user will normally provide its path or issue number.

No external issue tracker is configured for this repo.
