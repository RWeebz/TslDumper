---
status: accepted
---

# Separate layout identity from generated output settings

Selected Offset Layout rows previously used one string for semantic catalog
identity, dependency lookup, TUI display, provenance identity, and the emitted
Rust symbol. That made automatic decoder functions and Runtime Path Recipe rows
appear as an undifferentiated `function/recipe` type in the TUI. It also meant
renaming such a row would corrupt the stable identity used to validate decoder
roles or dependency-closed target recipes.

The Offset Manifest advances to schema 11. A layout row remains keyed by its
stable selected-catalog identity and may now have sparse publication settings:
an `enabled` state (default `true`) and an optional `output_name`. These settings
belong to the Selected Offset Layout because they control presentation only;
they never change a selector, Runtime Discovery Target, accepted value,
authority, recipe dependency, or decoder program.

There are exactly two generated row forms. `DecryptNameIndex` and
`DecryptNameNumber` are `fn` rows. All other rows are `const` rows, including
Runtime Path Recipes whose Rust type is `TargetRecipe`. Function output names
must be non-keyword Rust identifiers, constant output names must use
`SCREAMING_SNAKE_CASE`, and all output names share one unique Rust value
namespace. The TUI exposes `e` for the emitted name and `x` for enabled state,
and displays `[x]`/`[ ]` together with `fn`/`const` on every item row.

Core and Core Supporting identities remain canonical, non-renamable, and
enabled. Both FName decoder identities, every recipe in the selected target's
dependency closure, and every item named by External Consumer Coverage must be
enabled. Their output name may change when they are not Core. Other rows may be
disabled; the stable row and its setting remain in the manifest, but semantic
and reviewed-build-pinned generation omit it from the generated catalog,
provenance layout, and Rust. A disabled unresolved reflection selection does
not block publication because no output is requested from it.

Selected provenance advances to schema 13. It retains stable semantic item
identities and the enabled generated layout, including output-name overrides.
Renderers look up by stable identity and declare the configured output name.
This keeps dependency and authority validation canonical while maintaining an
exact Rust/provenance output-symbol bijection.

Schema-10 manifests have no row settings and therefore migrate losslessly to
enabled canonical defaults, but only through the existing explicit interactive
review path. Noninteractive loading never silently rewrites the manifest.

This decision partially supersedes ADR 0018's use of “generated-symbol key” for
layout membership: the key is now explicitly a stable catalog identity. It also
narrows ADR 0018's statement that layout never edits decoder items: layout may
edit only the emitted function name, never the decoder role, input offset,
program, or evidence.

## Considered options

- Renaming semantic item keys was rejected because decoder roles, recipe target
  identity, dependency closure, and external coverage all depend on canonical
  stable names.
- Removing disabled rows from the manifest was rejected because it loses
  reviewed intent and makes re-enabling or diagnosing unavailable output
  destructive.
- Treating recipes as a third generated form was rejected because they are
  ordinary typed Rust constants; `fn` versus `const` is the useful output-level
  distinction.
