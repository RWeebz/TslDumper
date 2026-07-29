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

The header explicitly reports `TslGame: DETACHED`, states that live-process
availability is not probed, and identifies the loaded capture and build. Lowercase
`s` and uppercase `X` keep that detached state and their progress dialog says that
they consume captured evidence only. During the Runtime Publication Selection
launched by `run --semantic-discovery`, uppercase `R` saves the manifest, closes
the TUI, performs a complete fresh capture through the ordinary validated live
pipeline, and then reopens detached review. The standalone `offset-generator`
does not retain enough live-capture configuration to do that, so `R` opens an
actionable notice instead of probing or attaching implicitly.

Rows that are required by Core, Core Supporting, decoder, target-dependency, or
External Consumer Coverage contracts render as `locked`. Lowercase `x` continues
to toggle only optional rows; attempting it on a locked row leaves the manifest
unchanged and emits a visible explanation in an Actions panel sized to retain the
status line.
