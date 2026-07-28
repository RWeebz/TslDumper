---
status: accepted
date: 2026-07-28
---

# Use Vim navigation and progress-tracked TUI actions

The Offset Generator uses normal-mode `j`/`k`, `h`/`l`, `Ctrl+u`/`Ctrl+d`,
`gg`, and `G` alongside arrow-key aliases, with independent horizontal and
vertical viewports for Browser, Layout, and Details. This supersedes ADR 0018's
choice to wrap Details instead of allowing horizontal pan: exact identities and
evidence routinely exceed a pane width, and explicit pan preserves them without
changing authority or persistent selection state.

`s` is save-only and uppercase `X` is the deliberate execute action: save and
generate in the detached Offset Generator, or save and continue during Runtime
Discovery review. Saving is queued behind a modal progress state so the terminal
draws manifest, generation, and completion stages before synchronous publication
work runs. Clean normal mode accepts `q`, Escape, or Ctrl+C immediately; dirty
state uses a visible discard-confirmation modal rather than a footer-only prompt.
