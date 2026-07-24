# Domain Docs

This workspace uses a single-context domain-doc layout.

## Before Exploring

- Read `docs/CONTEXT.md` for the normative domain policy and glossary.
- Read applicable ADRs under `docs/adr/` before changing related behavior.
- If either location does not exist, proceed silently.

## Layout

```text
/
├── docs/
│   ├── CONTEXT.md
│   └── adr/
└── src/
```

## Normative Context and Glossary

Use `docs/CONTEXT.md` as the normative domain, production-authority, and glossary guide for this repo. Prefer the canonical terms defined there, including PE Dump, Signature Scanning, XeDecrypt, GNames, GObjects, GObjects Walk, Reflection Walking, Property Offset, Native Offset, Offset Manifest, and SDK index.

## ADRs

ADRs live under `docs/adr/`. Consult applicable ADRs before changing related behavior and add a new numbered ADR for hard-to-reverse architectural decisions. ADR 0009 governs runtime semantic offset authority; ADR 0014 narrows it only for the exact-identity-gated default Build-Pinned SDK Capture.

If proposed work contradicts an existing ADR, surface the conflict explicitly instead of silently overriding the decision.

## Consumer Rules

- Read `docs/CONTEXT.md` before writing PRDs, issues, plans, implementation notes, discovery code, manifests, or generated provenance.
- Use canonical terms from the context instead of avoided synonyms.
- Treat `docs/CONTEXT.md` as normative policy and glossary, not as a scratchpad or implementation-progress log.
- Require every emitted constant to have an allowed authority and fail-closed tests. Semantic outputs require typed machine-readable provenance and relocation/ambiguity tests; build-pinned SDK facts require the complete identity gate, reviewed evidence, fixed sanity tests, and limited non-semantic outputs from ADR 0014.
- Keep known current and historical numbers confined to post-discovery test/debug oracles except for the single reviewed current-build definition authorized by ADR 0014.
