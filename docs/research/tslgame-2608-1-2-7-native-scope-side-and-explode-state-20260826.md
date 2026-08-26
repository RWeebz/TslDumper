# TslGame 2608.1.2.7 native offsets: ACTIVE_SCOPE_SIDE and EXPLODE_STATE

**Status:** EXPLODE_STATE is settled: owner, width, and the 2608.1.2.7 offset
(`0x638`) are established, a code-anchored + reflection-validated detector is
implemented and unit-tested, and only a live capture run remains to emit it.
ACTIVE_SCOPE_SIDE is half-settled: the owner class and the field's type are
established from the static SDK, but the exact byte offset is **not**, on either
build, and the external consumer's `0xF98` is inadmissible as written because it
lands on a reflected member in both dumps. No number in this note is production
authority. Under `docs/CONTEXT.md:899-905` a Native Offset requires Runtime
Semantic Discovery with exact captured class identity and exactly-one-candidate
acceptance, and under `docs/CONTEXT.md:70-78` proximity or equality to a known
value, and any numeric layout embedded in source, are named non-authorities.
Every offset below is validation and diagnostic evidence only.

## Scope

| Field | Value |
| --- | --- |
| Current build | `2608.1.2.7`, PE timestamp `0x6A8C1594` (`docs/research/tslgame-build-refresh-2608-1-2-7-20260826.md:10`) |
| Prior build | `2608.1.1.67`, PE timestamp `0x6A79AC3D` |
| Offsets under study | `ACTIVE_SCOPE_SIDE` (`RuntimeOffsetId::ActiveScopeSide`), `EXPLODE_STATE` (`RuntimeOffsetId::ProjectileExplodeState`) |
| External consumer | `external-loot-esp` (its `src/game/address.rs` is not present in this repo; sibling offsets are reconstructed from the generated `selected-offsets.rs`) |
| Method | Read-only static analysis of the generated SDK dumps and the Dumper source. TslGame and Cheat Engine were closed; no live probe was run. Every live-dependent claim is labelled below. |
| Live tooling | Deferred. The CE/Ghidra MCP servers were not exercised for this note. |

## Summary

| Offset | Owner class | Width | 2608.1.1.67 | 2608.1.2.7 | Confidence |
| --- | --- | --- | --- | --- | --- |
| `EXPLODE_STATE` | `TslGame.TslProjectile` | 1 byte | `0x628` | **`0x638`** | Confirmed (live-verified + detector implemented); production emit pending one capture run |
| `ACTIVE_SCOPE_SIDE` | `TslGame.TslWeapon_Gun` | 1 byte (`EScopeType`) | unconfirmed (external `0xF98` is inadmissible) | unconfirmed | Owner and type established; exact offset needs a live probe on both builds |

---

## ACTIVE_SCOPE_SIDE

### Owner class: `TslGame.TslWeapon_Gun` (established)

The external consumer records `ACTIVE_SCOPE_SIDE` next to four weapon fields. All
four resolve to exact reflected members of the gun class or its `ATslWeapon`
base on 2608.1.1.67, and the generated offsets match the external numbers to the
byte:

| External name | External offset | Reflected owner / member | Cite |
| --- | --- | --- | --- |
| `MESH_3P` | `0x7F0` | `TslWeapon::*911d29d62a` | `output/2608.1.1.67/selected-offsets.rs:668` |
| `FIRING_ATTACH_POINT` | `0x8B0` | `TslWeapon::*e760f77d8c` | `output/2608.1.1.67/selected-offsets.rs:669` |
| `SCOPING_ATTACH_POINT` | `0xC88` | `TslWeapon_Gun::ScopingAttachPoint` | `output/2608.1.1.67/selected-offsets.rs:670`, `output/2608.1.1.67/DUMP/TslGame_classes.h:10440` |
| `ZEROING_STATE_ARRAY` | `0xED8` | `TslWeapon_Gun::*564af5794b` (a `TArray`) | `output/2608.1.1.67/selected-offsets.rs:659`, `output/2608.1.1.67/DUMP/TslGame_classes.h:10459` |

Two of these (`ScopingAttachPoint`, `*564af5794b`) are declared in
`ATslWeapon_Gun` itself; the other two are inherited from `ATslWeapon`. The
class is `struct ATslWeapon_Gun : ATslWeapon`, full name `TslGame.TslWeapon_Gun`,
reflected span `0x1100` with inherited span `0x0AF0`
(`output/2608.1.2.7/DUMP/TslGame_classes.h:10415-10417`). `0xF98` is below
`0x1100`, so it sits inside this class's own reflected span, not a subclass tail.
The owner is `ATslWeapon_Gun` for a live gun instance. This is the exact class
identity a Native Offset requires (`docs/CONTEXT.md:899-905`).

### Width and value domain: a byte of `EScopeType` (established from the SDK)

The external consumer's domain is `Main=0, Right=1`. That is not a guess about a
bool; it is the low half of a reflected enum. `TslGame_struct.h` declares:

```
enum class EScopeType : uint8_t { Main = 0, Right = 1, Total = 2, None = 3, EScopeType_MAX = 4 };
```

(`output/2608.1.1.67/DUMP/TslGame_struct.h:3258-3265`). `EScopeType` is the
scope selector the gun class uses throughout: two of its members are
`TMap<EScopeType, ...>` keyed maps
(`output/2608.1.1.67/DUMP/TslGame_classes.h:10435`,
`output/2608.1.2.7/DUMP/TslGame_classes.h:10449` and `:10453`), and reflected
`EScopeType` members elsewhere are stored as a single byte
(`output/2608.1.1.67/DUMP/TslGame_struct.h:21633`). So `ACTIVE_SCOPE_SIDE` is
one byte holding an `EScopeType`: `Main` and `Right` are the two real sides, and
`Total`/`None` are sentinels. Width is 1 byte with high confidence. That the
live field actually carries `EScopeType` (and not, say, a scope-slot index that
happens to share the encoding) still wants one live confirmation.

There is no bare `EScopeType` member on `ATslWeapon_Gun` in either dump, so the
field is genuinely unreflected and is a Native Offset, not a Property Offset.

### The `0xF98` problem: it collides with a reflected member in both builds

`0xF98` cannot be taken at face value. In both dumps it lands squarely inside the
reflected scope-settings struct `F_bea77012cd _cf44e5fdd7`, and on a differently
typed field in each build:

| Build | Struct member | Struct base | `0xF98` resolves to | Cite |
| --- | --- | --- | --- | --- |
| 2608.1.1.67 | `F_bea77012cd _cf44e5fdd7` | `0x0F58` (size `0xB8`) | base + `0x40` = `U_ee7e814a97* ReticleSettings` (a pointer) | `output/2608.1.1.67/DUMP/TslGame_classes.h:10465`; struct `output/2608.1.1.67/DUMP/TslGame_struct.h:22362,22374` |
| 2608.1.2.7 | `F_bea77012cd _cf44e5fdd7` | `0x0F38` (size `0xB8`) | base + `0x60` = `float ScopeOuterBrightness` | `output/2608.1.2.7/DUMP/TslGame_classes.h:10457`; struct `output/2608.1.2.7/DUMP/TslGame_struct.h:22364,22380` |

A one-byte `EScopeType` cannot occupy an 8-byte reflected UObject pointer, and it
would not be the same member across the two builds anyway. The four sibling
offsets match 2608.1.1.67 to the byte, which rules out "the external table is for
a different build". The most likely reading is that the external consumer carried
`ACTIVE_SCOPE_SIDE` forward from an older layout without re-verifying it, exactly
the failure mode you would expect for a field whose live value almost never
changes (a canted-sight toggle). Treat `0xF98` as suspect validation evidence, not
as the offset. The real 2608.1.1.67 offset is unknown from static data alone.

### Why no uniform shift can carry the offset forward

`EXPLODE_STATE` was easy because `ATslProjectile` translated rigidly by `+0x10`
(see below). `ATslWeapon_Gun` did not translate rigidly. Its own body was
reshuffled between the two builds while the `ATslWeapon` base grew by a constant
`+0x10`:

| Member | 2608.1.1.67 | 2608.1.2.7 | Delta | Declaring class |
| --- | --- | --- | --- | --- |
| `MESH_3P` (`*911d29d62a`) | `0x7F0` | `0x800` | `+0x10` | `ATslWeapon` (base) |
| `FIRING_ATTACH_POINT` (`*e760f77d8c`) | `0x8B0` | `0x8C0` | `+0x10` | `ATslWeapon` (base) |
| `ScopingAttachPoint` | `0xC88` | `0xB00` | **`-0x188`** | `ATslWeapon_Gun` |
| `F_bea77012cd _cf44e5fdd7` | `0xF58` | `0xF38` | `-0x20` | `ATslWeapon_Gun` |
| `ZEROING_STATE_ARRAY` (`*564af5794b`) | `0xED8` | `0x1048` | **`+0x170`** | `ATslWeapon_Gun` |

Cites: 2608.1.2.7 values `output/2608.1.2.7/selected-offsets.rs:659,668,669,670`;
2608.1.1.67 values as tabled above. Three of the gun's own members moved by three
different deltas, one of them backwards by `0x188`. No single translation exists,
so the 2608.1.2.7 offset cannot be computed from the 2608.1.1.67 one even if the
latter were trustworthy. It has to be discovered against the live 2608.1.2.7
image. This is precisely the situation `docs/CONTEXT.md:70-78` is written for: a
numeric current-build layout embedded in source or config is never authority.

### Reflection anchor and code anchor (proposed)

The `EXPLODE_STATE` detector proves its owner by matching a `movss` displacement
to the exact reflected `TslProjectile::TimeTillExplosion` offset, then reading the
adjacent guard on the same base register (`src/runtime_offsets.rs:2980-2991`).
`ACTIVE_SCOPE_SIDE` needs the same shape: a reflected sibling of `ATslWeapon_Gun`
that a scope-side code cluster reads on the same base register as it reads or
compares the `EScopeType` byte.

Anchor candidates, best first:

- **`ScopingAttachPoint`** (`FName`, offset `0xB00` on 2608.1.2.7,
  `output/2608.1.2.7/DUMP/TslGame_classes.h:10419`). Its reflected name is stable
  and unobfuscated across builds, the same property `reflected_time_till_explosion`
  relies on for the projectile (`src/runtime_offsets.rs:2816-2837`). It is a clean
  reflection anchor for proving the base is an `ATslWeapon_Gun`.
- **The `TMap<EScopeType, ...>` maps** `_48d730d9a3` (`0xE50`) and `_3d393f8215`
  (`0xEC0`) (`output/2608.1.2.7/DUMP/TslGame_classes.h:10449,10453`). The active
  side is the natural key into these maps, so the byte is likely read right before
  a lookup into one of them. Map access is a hashed call rather than a plain
  `[base + disp]` read, so this is a semantic hint for where to look, not a
  displacement to match directly.
- **`F_bea77012cd _cf44e5fdd7`** scope-settings (`0xF38`,
  `output/2608.1.2.7/DUMP/TslGame_classes.h:10457`). Selecting per-side scope
  settings is a plausible co-read.

The **code anchor** to recover live: a `mov`/`movzx`/`cmp` byte read of
`[gun + X]` on the same base register as an anchor read, where `X`'s value is used
as an `EScopeType` (compared against `0`/`1`, or bounded by `Total`=`2`, or used to
index an `EScopeType`-keyed structure). `X` is the candidate `ACTIVE_SCOPE_SIDE`.
This is genuinely harder than `EXPLODE_STATE`: `EScopeType` bytes are common, and
the guard is an index rather than a distinctive `cmp ..., 0` on an
almost-always-zero lifecycle byte. The detector will need the extra constraint
that `X` is consumed as a scope selector, not merely read. Which exact anchor and
guard instruction to key on cannot be chosen from the dumps; it needs one
disassembly pass over the live 2608.1.2.7 `.text` (game running).

### Detector plan (mirror `discover_projectile_explode_state`)

A `discover_active_scope_side(module, snapshot) -> RuntimeDiscoveryRecord`
detector would follow the reference at `src/runtime_offsets.rs:2992-3094` closely:

1. **Reflection anchor lookup.** A helper like `reflected_scoping_attach_point`
   modelled on `reflected_time_till_explosion` (`src/runtime_offsets.rs:2816-2837`)
   returns the exact `TslWeapon_Gun::ScopingAttachPoint` selector and offset, or a
   typed `Unsupported` omission if the reflected anchor is absent.
2. **Scan `.text`.** Modelled on `scan_projectile_explode_state_offsets`
   (`src/runtime_offsets.rs:2845-2924`), find clusters that read the anchor
   displacement on some base register, then, in a bounded window on the same base
   (as `explode_state_guard_before` does, `src/runtime_offsets.rs:2929-2978`),
   recover a byte read whose value is used as an `EScopeType` selector. Reuse the
   window and offset bounds `MAX_PROJECTILE_STATE_WINDOW_BYTES` /
   `MAX_PROJECTILE_STATE_OFFSET` or size new ones for the gun class
   (`src/runtime_offsets.rs:2811-2812`).
3. **Exactly one.** Accept only when a single distinct guard displacement survives
   across all anchored clusters, matching the `[]` / `[offset]` / `ambiguous`
   arms of the reference (`src/runtime_offsets.rs:3026-3092`). Zero or many is a
   fail-closed `Unsupported` omission.
4. **Evidence.** Emit `SemanticAnchor::ExactClassName {
   full_name: "/Script/TslGame.TslWeapon_Gun" }` plus a
   `RuntimeValueInvariant`, two `ValidationEvidence` entries
   (`ExactClassMembership`, `CandidateExecutableStructure`), and a
   `DiscoveryDependency::ExactDeclaration` on the `ScopingAttachPoint` selector,
   exactly as `src/runtime_offsets.rs:3049-3081` does.

The result is a `RuntimeDiscoveryValue::MemberOffset { offset }`, the same typed
value `EXPLODE_STATE` produces.

### Wiring the detector (mirror ProjectileExplodeState)

`ACTIVE_SCOPE_SIDE` is already an unresolved manifest row and enum variant; only
the detector and its three call sites are missing. The pattern to copy:

| Step | ProjectileExplodeState (done) | ActiveScopeSide (to do) |
| --- | --- | --- |
| Enum variant | `src/sdk_snapshot.rs:368` | `src/sdk_snapshot.rs:366` (exists) |
| `should_run` | `true` at `src/capture_profile.rs:234` | currently in the `=> false` group at `src/capture_profile.rs:238`; flip to `true` |
| Capture loop | `src/live_capture.rs:988-1004` calls the detector and `push_runtime_record` | add a parallel `should_run` block calling `discover_active_scope_side` |
| Emit constant | `src/offset_generator.rs:1863-1866` maps `MemberOffset` to `EXPLODE_STATE` | add an arm mapping `MemberOffset` to `ACTIVE_SCOPE_SIDE` |
| Manifest row | `unresolved("EXPLODE_STATE", ...)` `src/offset_generator.rs:486` | `unresolved("ACTIVE_SCOPE_SIDE", ...)` `src/offset_generator.rs:404` (exists) |
| Unsupported text | `src/selected_publication.rs:3220-3222` | `src/selected_publication.rs:3214-3216` (replaced once the detector lands) |

Until then, the current unsupported diagnostic is correct: "Active Scope Side
requires a bounded weapon/scope state-transition detector and has no accepted
Runtime Semantic Discovery record" (`src/selected_publication.rs:3214-3216`).

### Confirmed vs needs-live-probe

- **Confirmed (static SDK):** owner class `TslGame.TslWeapon_Gun`; field is one
  byte of `EScopeType`; value domain `Main=0, Right=1, Total=2, None=3`; the field
  is unreflected; the external `0xF98` collides with a reflected member in both
  builds and is inadmissible as the offset.
- **Needs a live probe:** the actual byte offset on 2608.1.1.67 and 2608.1.2.7;
  the exact reflection anchor and guard instruction the detector keys on; live
  confirmation that the byte carries `EScopeType`.

---

## EXPLODE_STATE (reference approach, consolidated)

### Owner, width, domain

Owner `TslGame.TslProjectile`, one byte, declared in the class's own unreflected
hole. Established in `docs/research/tslgame-2608-1-1-67-explode-state-owner-width-domain-20260813.md`
by build-differential translation and five independent instruction-level type
checks. The value domain is only partially known (`0` means "not yet exploding";
the full enumeration is open), which is why the field is code-anchored rather than
sampled: its live value is almost always `0` and changes only during an active
explosion, so a bounded capture cannot observe a transition
(`src/runtime_offsets.rs:2980-2986`).

### 2608.1.2.7 offset: `0x638` (confirmed)

`ATslProjectile` translated rigidly by `+0x10` between the two builds. The
reflected sibling `TimeTillExplosion` moved `0x824` to `0x834`
(`output/2608.1.1.67/DUMP/TslGame_classes.h:8198`,
`output/2608.1.2.7/DUMP/TslGame_classes.h:8191`), and `ExplodeState` moved `0x628`
to `0x638` in step, verified live during the build refresh
(`docs/research/tslgame-build-refresh-2608-1-2-7-20260826.md:278-285`). The
detector's own unit test pins the pair: a reflected `TimeTillExplosion` at `0x834`
yields an anchored `ExplodeState` of `0x638`
(`src/runtime_offsets.rs:6306-6314`).

### Reflection anchor and code anchor

The reflection anchor is the exact reflected `TslProjectile::TimeTillExplosion`
property, found by name (`src/runtime_offsets.rs:2816-2837`). The code anchor is a
`movss xmm, [proj + TimeTillExplosion]` read whose disp32 equals that reflected
offset, proving the base register is an `ATslProjectile`
(`src/runtime_offsets.rs:2845-2924`). The candidate is the preceding
`cmp byte [proj + X]` impact guard on the same base register, recovered by
decoding a bounded window up to the `movss` (`src/runtime_offsets.rs:2929-2978`).
`X` is `ExplodeState`. Requiring exactly one distinct guard displacement across
all anchored clusters keeps it fail-closed
(`src/runtime_offsets.rs:2988-2991,3026-3092`).

### Detector and wiring (implemented)

`discover_projectile_explode_state` is implemented at
`src/runtime_offsets.rs:2992-3094`, emitting `SemanticAnchor::ExactClassName`
`/Script/TslGame.TslProjectile`, a `RuntimeValueInvariant`, two
`ValidationEvidence` entries, and a `DiscoveryDependency::ExactDeclaration`
(`src/runtime_offsets.rs:3049-3081`). It is wired: `should_run` returns `true`
(`src/capture_profile.rs:234`); the capture loop runs it and pushes the record
(`src/live_capture.rs:988-1004`); the generator emits `EXPLODE_STATE` from the
`MemberOffset` value (`src/offset_generator.rs:1863-1866`). Three fixture tests
cover the anchored hit and both fail-closed paths
(`src/runtime_offsets.rs:6306-6355`).

### Confirmed vs needs-live-probe

- **Confirmed:** owner, one-byte width, `0x638` on 2608.1.2.7, detector, wiring,
  unit tests.
- **Pending:** one end-to-end `run --semantic-discovery --generate` plus
  `offset-generator` on the live game to emit `EXPLODE_STATE` into
  `output/2608.1.2.7` (the game was closed at implementation time,
  `docs/research/tslgame-build-refresh-2608-1-2-7-20260826.md:304-308`). The full
  `ExplodeState` value domain beyond `0` is still open
  (`docs/research/tslgame-2608-1-1-67-explode-state-owner-width-domain-20260813.md:71-78`).

---

## Open questions and live-probe checklist

When TslGame and Cheat Engine are available on 2608.1.2.7:

1. **Read `EScopeType` across live guns.** Attach to a live `ATslWeapon_Gun`,
   read the candidate scope-side byte across several gun instances, and confirm it
   holds `{0,1,2,3}`. A gun with a canted sight equipped, toggled between main and
   side aim, should flip the byte `0` to `1`. This both finds the offset and
   confirms the `EScopeType` type.
2. **Find the code anchor.** Disassemble the live `.text` for reads of
   `[gun + ScopingAttachPoint]` (or an `EScopeType`-keyed `TMap` lookup) and look
   for an adjacent byte read on the same base whose value selects the side. That
   displacement is the offset the detector must reproduce. Record whether
   `ScopingAttachPoint`, one of the two `TMap<EScopeType, ...>` members, or the
   `F_bea77012cd` scope-settings struct is the cleanest co-read.
3. **Pin both builds.** Recover the true 2608.1.1.67 offset the same way, so the
   external consumer's stale `0xF98` can be corrected rather than trusted, and so
   the detector can be regression-tested against a known-good pair the way
   `EXPLODE_STATE` is (`src/runtime_offsets.rs:6306-6314`).
4. **Confirm read width.** Verify the consumer reads the byte with a byte-width
   access (`mov al` / `movzx` / `cmp byte`), not a dword, matching the
   `EScopeType : uint8_t` declaration.
5. **Emit `EXPLODE_STATE`.** Run the full capture and generator once on the live
   game so `output/2608.1.2.7` carries the `0x638` constant from a
   current-invocation record rather than from this note.

## Non-authority statement

Nothing here may be copied into `pattern-catalog.yaml`, `offset-selections.yaml`,
or `src/` as a value. `0xF98`, `0x628`, `0x638`, and every sibling offset are
validation and diagnostic evidence only. `ACTIVE_SCOPE_SIDE` stays an unresolved
manifest row (`src/offset_generator.rs:404`) with a fail-closed unsupported
diagnostic (`src/selected_publication.rs:3214-3216`) until a current-invocation
capture supplies the value through the detector described above. Per
`docs/CONTEXT.md:1214-1238`, only Runtime Semantic Discovery over bounded live
state, with exact captured class identity and exactly-one-candidate acceptance,
can produce the number.
