---
status: proposed
date: 2026-07-29
---

# Expose SDK traversal through a stateless JSON-first CLI adapter

## Context

The Offset Generator TUI and noninteractive tooling need identical answers for
direct-declaration search, inline-struct targets, component offsets, and
composed totals. Driving terminal keystrokes or independently reimplementing
breadcrumbs would create two interpretations and repeat the mismatch this
adapter is intended to diagnose.

## Decision

Place exact property resolution and composed inline-struct traversal in one
in-process `sdk_traversal` module. The TUI, manifest resolver, and CLI cross the
same interface. `SdkDeclarationBrowser` remains the single interpretation of
declaration search and stable browser identities.

Add a stateless `sdk-query` command with `search` and `traverse` subcommands.
Each invocation loads and verifies one SDK index and its authority-bound
canonical presentation. No navigation state persists between invocations.

Schema-versioned JSON is the stable output contract. Human-readable text is a
renderer over the same typed result and does not recompute targets or offsets.
Search results retain exact identities and bounded work accounting.

Convenience traversal accepts
`PACKAGE::OWNER::PROPERTY[::PROPERTY...]`, but every owner and direct property
segment must resolve exactly once. Missing or ambiguous segments return
structured diagnostics and exact candidates. Callers may retry with a JSON
path of property identities containing owner, raw name, offset, and declaration
index.

## Consequences

- TUI, generated selections, and CLI traversal share boundary checks, target
  validation, overflow handling, component offsets, and totals.
- Humans and automation can compare the same JSON without scraping terminal
  layout.
- Exact identity requests are capture-specific; stale declaration indices or
  offsets fail closed.
- SDK loading remains the dominant cost for separate one-shot invocations. A
  stateful shell may be added later only as another adapter over the same
  modules.

## Rejected alternatives

- **Automate TUI keystrokes** — terminal layout is presentation, not a stable
  interface.
- **Duplicate traversal inside the CLI** — fixes would drift between callers.
- **Make text the wire contract** — display changes would break automation.
- **Select the first name match** — declaration ordering is not identity
  authority.
- **Start with a stateful REPL** — hidden session state makes reproduction and
  human/agent comparison harder.
