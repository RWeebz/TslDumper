# Interactive offset onboarding via `sig-review`

**Status:** Superseded by ADR 0008 and ADR 0009. `sig-review` and `sig-maker` are
retired from the product command surface. ADR 0009 also supersedes the residual
production authority previously granted to current-build bootstrap locators,
manual/native signatures, match indexes, and directly maintained numeric engine
definitions. The text below is historical only where it conflicts with ADR 0009
or `docs/CONTEXT.md`.

The Dumper gains a third subcommand, `sig-review`, that onboards a verified offset end-to-end: writes the value to `reference.toml`, the catalog entry to `pipeline.toml`, generates signature candidates from a static PE dump, and runs an interactive self-verification loop where the operator iterates on window size, wildcards, and candidate selection until the pattern re-resolves to the reference value. This sits alongside the existing batch `sig-maker` (non-interactive, writes `signatures.toml` only) because the two serve different workflows: `sig-maker` for quick batch generation on offsets that auto-resolve, `sig-review` for stubborn offsets needing manual pattern crafting.

## Considered Options

- **Batch review (`git add -p` style)** — run full sig-maker, walk through all ambiguous results at once. Rejected: the operator works on one offset at a time when bringing verified values from the external project, and wants full attention per offset with the PE dump loaded once.
- **Fold into `sig-maker` as `--batch` flag** — one command, two modes. Rejected: the two commands write to different sets of files (sig-review writes all three TOMLs; sig-maker writes only `signatures.toml`) and have different dependencies (sig-review needs `--value` for new offsets; sig-maker requires offsets already in `reference.toml`). Coupling them adds flags without reducing complexity.
- **Non-interactive report + manual edit** — output a `review.toml` for hand-editing. Rejected: the iteration loop ("verify again and again") needs real-time match-count feedback on every pattern tweak; a static report doesn't close that loop.

## Consequences

- Struct-internal offsets (e.g., `BallisticCurve` at `+0x28`) must first be checked by SDK Audit. Proven non-reflected members are recorded with an explicit `manual` or `native_signature` source.
- Self-verification allows non-unique patterns when the result rule (`first`, `last`, `index(N)`) selects the correct match, matching the existing reference signatures where the operator manually picks "choose second result" or "choose last."
- Superseded by ADR 0003: exact SDK resolution is authoritative for SDK-backed entries. Signature Review rejects those entries; comparison references cannot fill or override them.
