# PlayerCameraManager camera-cache FOV: SDK, TUI, and CLI parity

Date: 2026-07-29

## Conclusion

The checked-in SDK output and the Offset Generator TUI do use the same captured
declarations. The apparent disagreement is a presentation and lookup-semantics
gap, not a different capture:

- `Engine::PlayerCameraManager::DefaultFOV` is one directly declared scalar
  Property Offset, `0x1660` ([SDK index](../../output/sdk-index.json#L262830),
  [canonical C++](../../output/DUMP_CANONICAL/Engine_classes.h#L1389)).
- `Engine::PlayerCameraManager::FOV(float)` is a function, not a property
  ([canonical C++](../../output/DUMP_CANONICAL/Engine_classes.h#L1635)).
- `CAMERA_CACHE_FOV = 0x1790` is a checked inline-struct composition, not a
  declaration named `FOV` directly on `PlayerCameraManager`. Its exact path is
  `Engine::PlayerCameraManager::*6335449dc4 +
  Engine::*9d56dd3f63::*46fa0679ed + Engine::*3fa18c2864::FOV`, with component
  offsets `0x1770 + 0x10 + 0x10` ([manifest](../../offset-selections.yaml#L119),
  [generated constant](../../output/selected-offsets.rs#L129),
  [typed provenance](../../output/selected-offsets-provenance.json#L1904)).

The TUI can traverse that exact composition manually. What it cannot do is infer
the three-step composition from a declaration search for
`PlayerCameraManager FOV`. Search contains one document per exact directly
declared aggregate, property, function, enum, or enum variant. It does not index
reverse inline-struct reachability or synthesize composed paths. Therefore
`package:engine owner:playercameramanager property:fov` matches the direct
`DefaultFOV` property only, while the desired terminal search result is owned by
the opaque struct `Engine::*3fa18c2864`.

There is currently no noninteractive lookup adapter. The CLI can open the TUI or
generate from an already reviewed manifest, but it cannot run the TUI's search
or composition lookup and print the result.

## One capture, two projections

SDK artifact emission takes one `SdkSnapshot` and uses it to write the raw C++
SDK, canonical C++ companion, Canonical Name Overlay, and JSON index
([emission](../../src/sdk_snapshot.rs#L3996)). The pinned publication gate then
reloads the staged JSON and requires it to equal the retained snapshot before
accepting the artifacts ([validation](../../src/pinned_sdk.rs#L1227)).

The Offset Generator independently reloads that JSON through the typed loader,
reports Reading/Deserializing/Normalizing/Verifying, validates the capture-bound
canonical projection, and only then creates the TUI
([CLI load](../../src/main.rs#L678), [TUI construction](../../src/tui.rs#L483)).
The browser itself owns those same shared verified snapshot and presentation
inputs ([browser construction](../../src/sdk_browser.rs#L311)). This is also the
accepted architectural rule: one in-process SDK Declaration Browser is the
production interpretation of search, inheritance, sorting, and navigation
([ADR 0024](../adr/0024-indexed-sdk-declaration-browser-and-enum-links.md#L19)).

The current evidence input audited here is schema 18, build
`v2607.1.1.103`, capture `capture-33616-1785275318318708300`
([index identity](../../output/sdk-index.json#L1)). Its SHA-256 is
`931C577A1263AC7AA1F073BC05BDA8FC98FD95E1BD8BC1B3B3A8A831039CF99C`;
the companion overlay SHA-256 is
`ADAE84322003AB36CC562339153A7F501DF41992F542F40E37FCAFFB50E50652`.

## Exact camera-cache path in the current SDK

The three declarations are independently present in the index and canonical
C++ output:

| Step | Exact direct declaration | Boundary/target | Component |
|---:|---|---|---:|
| 1 | `class Engine::PlayerCameraManager::*6335449dc4` | `inline_struct` to `struct Engine::*9d56dd3f63` ([index](../../output/sdk-index.json#L263122), [C++](../../output/DUMP_CANONICAL/Engine_classes.h#L1414)) | `0x1770` |
| 2 | `struct Engine::*9d56dd3f63::*46fa0679ed` | `inline_struct` to `struct Engine::*3fa18c2864` ([index](../../output/sdk-index.json#L487447), [C++](../../output/DUMP_CANONICAL/Engine_struct.h#L9087)) | `0x10` |
| 3 | `struct Engine::*3fa18c2864::FOV` | terminal scalar ([index](../../output/sdk-index.json#L477348), [C++](../../output/DUMP_CANONICAL/Engine_struct.h#L7788)) | `0x10` |

The total is `0x1770 + 0x10 + 0x10 = 0x1790`. The generic exact-path resolver
checks each direct declaration for exactly one match, requires each nonterminal
step to be an inline struct whose exact target equals the next owner, sums with
overflow checking, and returns the components separately
([resolver](../../src/offset_generator.rs#L1087)). The generated constant and
provenance are therefore the repeatable result of the persisted exact path, not
a hidden field injected into the TUI.

The raw leading `*` spellings are exact selector identity. Canonical rendering
sanitizes those particular property symbols to `_6335449dc4` and `_46fa0679ed`
without changing their saved raw selectors; the domain policy explicitly keeps
canonical names presentation-only ([Canonical Name Overlay](../CONTEXT.md#L724)).

## Why declaration search does not find the composed result

`SdkDeclarationBrowser` constructs search documents by iterating every aggregate
and then each aggregate's direct properties and functions
([document construction](../../src/sdk_browser.rs#L1870)). A property document
records the direct package, direct owner, raw/canonical property spelling, type,
offset, and flags ([property document](../../src/sdk_browser.rs#L1942)). It does
not include ancestors that contain that property through inline structs.

The parser lowercases whitespace-separated tokens. `package:`, `owner:`,
`property:`, `type:`, and `kind:` are structured fields; all residual tokens
must occur in the same document. Structured text fields use substring matching,
not equality ([parser and matcher](../../src/sdk_browser.rs#L1777)). Search
results contain each matching exact direct declaration once, as required by the
domain model ([Declaration Search Result](../CONTEXT.md#L802)).

Applying those exact predicates to the current index produced:

| Query | Direct property results | Consequence |
|---|---:|---|
| `package:engine owner:playercameramanager property:fov` | 1: `PlayerCameraManager::DefaultFOV @ 0x1660` | This is not camera-cache FOV. |
| `playercameramanager fov` with property-kind scope | 1: the same `DefaultFOV` | Both residual terms must be in one direct property document. |
| `property:fov` | 29 | Includes `Engine::*3fa18c2864::FOV @ 0x10`, but provides no reverse path from `PlayerCameraManager`. |
| `package:engine owner:*3fa18c2864 property:fov` | 1: `Engine::*3fa18c2864::FOV @ 0x10` | Finds only the terminal component. |
| `package:engine owner:playercameramanager property:6335449dc4` | 1: the `0x1770` inline root | Finds the first traversable component. |
| `package:engine owner:*9d56dd3f63 property:46fa0679ed` | 1: the `0x10` inline middle | Finds the second traversable component. |

This was a read-only mirror of `ParsedSearch::matches` over direct property
documents in `output/sdk-index.json`; canonical spellings for these queried
properties do not differ except for `*` becoming `_` in presentation. The broad
`property:fov` count deliberately demonstrates why terminal-name-only lookup is
not an exact camera-cache identity.

## The manual TUI path that does work

The inline traversal is implemented one layer above `SdkDeclarationBrowser`.
Browser activation handles search reveal, enum navigation, relationships, and
expand/collapse; an ordinary property returns no browser activation
([activation](../../src/sdk_browser.rs#L471)). `TuiState::navigate_selected`
then inspects that property. If its boundary is `InlineStruct`, it adds the
component offset, pushes the raw selector breadcrumb, changes the current owner
to `normalized_type.target`, and reveals that exact aggregate
([TUI composition](../../src/tui.rs#L911)).

A repeatable current-artifact route is:

1. Open `/` search and apply
   `kind:property package:engine owner:playercameramanager property:6335449dc4`.
2. After applying the query, press Enter once on the search result to clear
   search and reveal the exact property. Press Enter again to traverse its
   inline target. The accumulated breadcrumb is now `0x1770`.
3. Search for
   `kind:property package:engine owner:*9d56dd3f63 property:46fa0679ed`.
   Reveal it with Enter, then press Enter again to traverse. The accumulated
   breadcrumb is now `0x1780`.
4. Search for
   `kind:property package:engine owner:*3fa18c2864 property:fov`, then reveal the
   result. The selected scalar's local offset is `0x10`; it is the terminal
   member and is not itself traversable.
5. Press `a` on that property if the intent is to save an alias. The TUI's
   active path appends the selected terminal property to the existing
   breadcrumbs ([active path](../../src/tui.rs#L602)), and the resolver reports
   the complete `0x1790` composition.

The extra Enter after selecting a search hit is intentional: activation first
clears search and reveals the exact declaration, then a later activation acts on
the revealed property ([search reveal](../../src/sdk_browser.rs#L475),
[TUI reveal handling](../../src/tui.rs#L935)).

One UI detail can make the correct path look wrong: the header's
`accumulated` value sums only already-traversed breadcrumbs
([header](../../src/tui.rs#L3047)). While the terminal FOV row is merely
selected it therefore shows `accumulated: 0x1780`; the row/details show its
local `+0x10`. The saved active path includes both and resolves to `0x1790`.

## CLI audit

The current runtime help is:

```text
Usage: dumper.exe offset-generator [OPTIONS]

  --index <INDEX>
  --selections <SELECTIONS>
  --output <OUTPUT>
  --generate
  --kind <KIND>
```

There is no query, lookup, selector, path, output-format, or noninteractive
browse option. `--generate` consumes an already reviewed manifest and writes
artifacts; it is not a declaration lookup ([arguments](../../src/main.rs#L206),
[generate route](../../src/main.rs#L694)). A read-only invocation against the
current index completed Reading, Deserializing, Normalizing, Verifying, and
canonical validation, then failed with the explicit
`offset-generator requires an interactive terminal` gate
([gate](../../src/main.rs#L708)).

Repository search found no other production command constructing
`SdkDeclarationBrowser`; the TUI and browser tests are its callers. Therefore
an operator and an agent do not currently have one supported, scriptable lookup
surface that guarantees identical browser results.

## Narrow adapter seam for planning

The smallest parity-preserving adapter should call the existing interpretation,
not independently grep headers or reimplement JSON search:

1. Reuse the existing typed SDK load, full verification, and Canonical Name
   Overlay validation from `run_offset_generator`.
2. Construct `SdkDeclarationBrowser` with those exact shared inputs, apply the
   same `KindScope`, `set_search`, and range `view`, and serialize stable raw
   identities plus canonical labels. This makes direct-query cardinality and
   labels equal to the TUI by construction.
3. Keep composition separate and explicit. A known exact selector path can be
   validated by the existing `resolve_selection`. If the desired CLI also
   discovers paths from a root aggregate to a terminal name, it needs a shared,
   cycle-safe inline-struct path enumerator and must return every exact candidate
   or an ambiguity; it must not silently equate `DefaultFOV`, the `FOV`
   function, and a nested scalar.
4. Extract/share the small composition-navigation state currently embedded in
   `TuiState` if CLI traversal and TUI traversal must be behaviorally identical.
   Wrapping only `SdkDeclarationBrowser::set_search` provides direct declaration
   parity but cannot answer `CAMERA_CACHE_FOV = 0x1790` from an unqualified
   `PlayerCameraManager FOV` query.

This seam is consistent with ADR 0024's one-browser decision. Creating a second
JSON query implementation would restore the exact two-interpretation drift that
the ADR rejected.

## Verification log

Commands were run from the repository root with no live attachment and no
product writes:

```powershell
graphify reflect --if-stale
graphify query "player camera manager property sdk tui browser search declaration inheritance snapshot filter" --budget 4000

target\release\dumper.exe offset-generator --help
target\release\dumper.exe offset-generator `
  --index output/sdk-index.json `
  --selections offset-selections.yaml `
  --output output/selected-offsets.rs

cargo test --quiet search_returns_each_exact_declaration_once_and_range_formats_only_the_viewport
cargo test --quiet state_supports_add_retarget_rename_remove_and_inline_breadcrumbs
cargo test --quiet search_dialog_buffers_typing_until_the_query_is_applied

Get-FileHash output/sdk-index.json -Algorithm SHA256
Get-FileHash output/canonical-name-overlay.json -Algorithm SHA256
```

The three focused tests passed. The noninteractive command failed only at the
documented terminal gate after verified load/canonical validation, confirming
the absence of a supported read-only CLI browse route.

## Terminology and decisions for the planning interview

Existing canonical terms should remain distinct:

- **Declaration Search Result**: one exact directly declared fact; never an
  inferred composed path.
- **Property Offset**: one exact direct member offset.
- **checked inline-struct composition** / **exact selector path**: the validated
  sequence whose component Property Offsets sum to the consumer value.
- **CLI presentation adapter** (candidate term): a non-authoritative adapter over
  the same verified SDK Declaration Browser and composition resolver.

The planning interview should decide:

1. Is the first deliverable strict TUI search parity, composed-path lookup, or
   both as visibly separate operations?
2. Must a composed lookup accept an explicit exact path only, or enumerate all
   inline-struct paths from a root and fail visibly on ambiguity?
3. Is stable machine-readable JSON required in addition to human text, and
   which provenance fields (build, capture ID, raw path, component offsets,
   canonical labels) are mandatory?
4. Should search gain an exact-match operator, or must the CLI preserve today's
   case-insensitive substring/AND semantics byte-for-byte?
5. Should the TUI show a prospective total (`accumulated + selected local
   offset`) so a selected terminal member visibly agrees with generated output
   before it is saved?

No domain glossary or ADR change is made by this research note.
