# ADR 0017: Select runtime discovery targets before reattachment

## Status

Accepted

## Context

ADR 0013 makes the SDK and SDK index durable before a same-PID runtime
reattachment. The current selector TUI runs only after that runtime phase and
shows runtime discoveries as read-only, while the runtime capture request is a
fixed first-milestone profile. That ordering cannot express the desired
workflow: use the newly captured SDK to choose additional World-rooted goals,
then discover only the required live paths after reattachment.

The requested consumer surface also contains flat Rust constants. Exact
reflected declarations can authorize some of those scalar aliases, but fields
that contain encrypted pointers, arrays, or native containers cannot by
themselves describe a usable traversal. ADR 0015's typed recipes therefore
remain the authoritative live contract.

## Decision

### Detached selection boundary

The request-driven selector workflow has this order:

```text
attach
  -> bootstrap and the one complete walk of each registry
  -> reflection declarations
  -> verify and emit the C++ SDK and base SDK index
detach
  -> load the emitted SDK index in the TUI
  -> select Runtime Discovery Targets and exact reflected aliases
  -> save a dependency-closed Runtime Discovery Request
reattach to the same PID
  -> verify module identity, SDK provenance, and the private handoff
  -> discover GWorld
  -> run each selected target once
  -> enrich the SDK index with accepted recipes and typed omissions
detach
  -> generate the selected Rust aliases and matching provenance
```

The TUI never directs individual memory reads while attached. It offers
save-only and save-and-continue actions. Save-only preserves the SDK and
request without reattaching. A noninteractive run may consume an already saved
request; when selection or review is required without a terminal, it preserves
the SDK and reports the command needed to resume.

The request persists semantic target IDs, exact selectors, stable aliases, and
explicit compatibility options. It never stores resolved offsets, live
addresses, pointer-decoding results, or accepted recipes. Target prerequisites
are expanded and cycle-checked before reattachment.

The same-PID, module-identity, capture-provenance, and zero-additional-registry-
walk gates from ADR 0013 remain mandatory. If the process exits or retained
addresses churn while the TUI is open, runtime discovery fails closed, keeps
the SDK and request, and requires a new capture. It never refreshes the
handoff by repeating a GNames or GObjects Walk.

### Goal-oriented targets

The TUI selects terminal goals rather than prerequisite offsets:

| Target | Dependency-closed live path | Canonical compatibility aliases |
|---|---|---|
| Actor List | `UWorld -> ActorLevel -> Actor Container -> Actor Array` | `CURRENT_LEVEL`, `ACTOR_CONTAINER`, `ACTORS_ARRAY` |
| Player Controller | `UWorld -> GameInstance -> LocalPlayers[0] -> LocalPlayer -> PlayerController` | `GAME_INSTANCE`, `LOCAL_PLAYERS`, `PLAYER_CONTROLLER` |
| Local Pawn | Player Controller plus independently validated `AcknowledgedPawn` and `Controller::Pawn` alternatives | `LOCAL_PAWN`, `CONTROLLER_PAWN` |
| Camera Manager | Player Controller to `PlayerCameraManager` | `PLAYER_CAMERA_MANAGER` |
| Root Component | Actor List cohort to exact `Actor::RootComponent` instances | `ROOT_COMPONENT` |

Selecting Local Pawn or Camera Manager automatically includes Player
Controller. Selecting Root Component automatically includes Actor List so its
live pointer recipe is validated across a bounded cohort of exact retained
Actors rather than depending on one optional local pawn.

`LOCAL_PLAYERS` is canonical because the GameInstance field is an array.
`LOCAL_PLAYER` may be generated only as an explicitly requested deprecated
compatibility alias for that same field; it never means element `[0]`.

The Actor List target keeps the Level-to-container edge and the container-local
array header separate. `ACTOR_CONTAINER` names the former and `ACTORS_ARRAY`
names the latter. Complete array geometry remains in the recipe and
provenance.

For ActorLevel, exact `CurrentLevel` and `PersistentLevel` declarations
normalize only when they have the same member offset and resolve to the same
live `ULevel`. Different valid Levels are ambiguous and emit neither an Actor
List recipe nor `CURRENT_LEVEL`.

The Local Pawn target requires separate accepted recipes for
`PlayerController::AcknowledgedPawn` and `Controller::Pawn`.
`AcknowledgedPawn` is the preferred consumption path and `Pawn` is used when
the preferred terminal is null. Numeric equality or success on either path is
never authority for the other.

### Alias and recipe authority

Every selected scalar is classified independently:

- A **Property Offset Alias** comes from one exact SDK declaration, or an
  accepted Semantic Alias under the existing reflection rules. It may be
  generated when the optional live recipe for that field is unavailable.
- A **Runtime Offset Alias** comes only from one accepted Runtime Path Recipe.
  Native `ACTOR_CONTAINER` and `ACTORS_ARRAY` aliases therefore never survive a
  failed Actor List target.
- A complete Runtime Path Recipe records the source and destination roles,
  member or container-relative location, Raw or Xe pointer recipe, transition
  kind, and array geometry. A flat alias never replaces these facts.

Accordingly, an exact SDK-backed `ROOT_COMPONENT`, `LOCAL_PAWN`,
`CONTROLLER_PAWN`, or `PLAYER_CAMERA_MANAGER` alias can remain available when
the current live state cannot close its optional traversal. The Discovery
Report records the live target omission and generated provenance does not claim
runtime validation for the scalar.

Known numeric values are post-discovery oracles only. The values shown by an
external consumer, old SDK, Cheat Engine, or Ghidra cannot seed a request,
choose a declaration, rank a detector, or fill an omission.

### Per-target outcomes and publication

Each selected target independently produces either one complete accepted recipe
or one typed omission. Failure of Camera Manager, for example, does not discard
an accepted Actor List or Player Controller target. SDK-authorized Property
Offset Aliases are likewise independent of an optional live recipe.

The artifact set is still transactional: request validation, alias uniqueness,
recipe validation, provenance bijection, and every selected target outcome are
checked before replacement. A target never publishes a partial recipe, and an
old successful recipe is never retained as current after a new omission.

This selector-generated catalog is separate from ADR 0016's fixed Core Offset
Catalog and fixed optional Runtime Enrichment. TUI selections do not add
top-level fields to that production contract. The selector workflow writes its
own caller-selected Rust/provenance outputs and refuses to replace the fixed
catalog pair implicitly.

## Consequences

- The SDK remains useful if the operator stops at selection or runtime
  reattachment fails.
- Interactive choice is reproducible because the saved request contains
  semantic intent rather than resolved numbers.
- Consumers retain familiar scalar names while typed recipes carry the
  information required to traverse encrypted pointers, arrays, and containers.
- A game state that lacks a pawn or camera can still produce exact SDK-backed
  aliases without falsely claiming a working live path.
- Adding a new terminal requires a reviewed target ID, dependency closure,
  detector, typed recipe/provenance representation, TUI presentation, and
  relocation and ambiguity tests; it is not created by adding another raw
  offset checkbox.

## Supersedes and preserves

This ADR supersedes ADR 0008 only where ADR 0008 excludes runtime targets and
pointer-chain goals from the selector TUI. It preserves ADR 0008's exact
declaration identity and inline-path rules for SDK-only selection.

It preserves ADR 0013's durable SDK boundary and same-session reattachment
gates, ADR 0015's typed-recipe authority, and ADR 0016's fixed production Core
Offset Catalog and Runtime Enrichment contract.

