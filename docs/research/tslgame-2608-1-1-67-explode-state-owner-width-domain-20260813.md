# TslGame 2608.1.1.67 ExplodeState owner, width, and value domain

**Status:** Owner settled; width established as one byte; value domain **only
partially** established. This record answers the owner question from static
layout and build-differential evidence, confirms it at instruction level, and
records exactly what remains open and why. No value here is production
authority: `0x628`, `0x648`, and every offset in `target_offset.txt` are
validation evidence only under `docs/CONTEXT.md`, and none of them may
generate, rank, select, disambiguate, or fill a candidate.

## Build and scope

| Field | Value |
| --- | --- |
| User build label | `2608.1.1.67` |
| PE timestamp | `0x6A79AC3D` |
| `SizeOfImage` | `0x1A3CB000` |
| Analysed image | `target/version-refresh-2608.1.1.67/TslGame_dump.exe` (`ImageBase 0x7FF6CFBC0000`, `.text` RVA `0x1000` size `0x0F798000`) |
| Comparison build | `2607.1.2.3` (`2607.1.2.7` carries an identical `ATslProjectile` layout and is interchangeable here) |
| Reference value under test | `ExplodeState` observed `0x648` on 2607.1.2.3, `0x628` on 2608.1.1.67 |
| CE MCP | **Unavailable this session.** Cheat Engine was not running and the v12/v99 bridge pipe was not reachable. No process was opened; PID `34864` was never touched. |
| Ghidra MCP | **Unavailable this session.** `list_instances` returned no running instance; only the idle `bridge-mcp-ghidra` helper was present. |
| Method actually used | Read-only static analysis: published SDK dumps for both builds; direct read-only PE parsing of the dumped image; and capstone disassembly with multi-run-in resynchronisation, since the image carries no usable function table. |
| Mode | Read-only. No write, allocation, injection, debugger, breakpoint, process pause, Lua, or live-function execution. No cheat table. No production source or manifest changed. |

## Evidence

| Observation | Result |
| --- | --- |
| Image identity | The dumped image's PE timestamp `0x6A79AC3D` matches the Ghidra project folder `/current-6A79AC3D`, confirming it is the 2608.1.1.67 build and not a stale artifact. |
| Reflection reachability | `0x628` falls inside `ATslProjectile`'s `char pad_620[0xC]` (`output/2608.1.1.67/DUMP/TslGame_classes.h:8113`, hole spans `0x620`-`0x62B`). `AkComp` is at `0x618`; the next reflected member is `int32_t _ab041344dd` at `0x62C`. The field is not a UProperty and is not reachable by GObjects reflection, as charting established. |
| **Build-differential translation (primary owner test)** | Between 2607.1.2.3 and 2608.1.1.67 the whole of `ATslProjectile`'s body translated by a **constant `-0x20`**: `UObject` span `0x30`→`0x28` (`-0x8`), `AActor` span `0x410`→`0x3F8` (`-0x18`), and `ATslProjectile`'s leading pad `0xE0`→`0xD8` (a further `-0x8`). Every member follows: `CollisionComp` `0x4F0`→`0x4D0`, `MovementComp` `0x578`→`0x558`, `EProjectileExplosionStartType` `0x590`→`0x570`, `ImpactSound` `0x630`→`0x610`, `AkComp` `0x638`→`0x618`, the `0xC` hole `0x640`→`0x620`, the following `int32` `0x64C`→`0x62C`, `ExplosionDelay` `0x6A0`→`0x680`, `PreExplosionSound` `0x838`→`0x818`, `PreExplosionTime` `0x840`→`0x820`, `TimeTillExplosion` `0x844`→`0x824`. The observed `ExplodeState` moved `0x648`→`0x628`, exactly `-0x20`, and holds the same slot inside the same hole (`hole + 0x8`) in both builds. |
| **AirDrop / DeadBox family translated differently** | The `AItemPackage` family absorbed only the `AActor` shrink, i.e. **`-0x18`**, its own bodies unchanged: `AItemPackage` span `0x630`→`0x618`, `AFloorSnapItemPackage` `0x670`→`0x658`, `ACarePackageItem` `0x778`→`0x760`, `ATslDeathDropItemPackage` `0x818`→`0x800`. Under that hypothesis the 2607 value `0x648` would predict `0x630` on 2608, **not** `0x628`. The observed pair discriminates the two candidate owners numerically. |
| AirDrop slot is a reflected pointer | In `ACarePackageItem`, `0x628` (2608) is the fully reflected `AActor* parachute` and `0x648` (2607) is the reflected `TSubclassOf<AActor> ParachuteClass`. A byte-valued state field cannot occupy reflected 8-byte pointer properties in both builds, and the two observations would not even name the same member. |
| AirDrop base class does not reach the offset | `AItemPackage`'s reflected span **ends at `0x618`** on 2608, so `0x628` is past its end; only derived classes reach it, and those slots are the reflected pointers above. |
| DeadBox already has a reflected state enum | `ATslDeathDropItemPackage` carries `EDeathDropBoxMovementState _7cc24ae380` at `0x6A4` — reflected, and elsewhere. The DeadBox state concept is already reachable by reflection and is not this field. |
| Reference tree's own sibling resolves to the projectile | The `Full Offset Tree_[unknowncheats.me]_.html` branch that files `ExplodeState` under "AirDrop / DeadBox" lists `TimeTillExplosion` beside it. `TimeTillExplosion` resolves to `TslGame::TslProjectile::TimeTillExplosion` and is already published at `0x824` by GObjects reflection (`output/2608.1.1.67/selected-offsets.rs`). The branch is a taxonomy error; its contents point at `ATslProjectile`. The tree carries symbolic keys (`["ExplodeState"]`), no numbers, so it is not an offset source at all. |
| Reference numbers were captured against the projectile | `target_offset.txt:195-196` places `TimeTillExplosion = 0x844` immediately above `ExplodeState = 0x648`. `0x844` is the confirmed 2607.1.2.3 `ATslProjectile::TimeTillExplosion` offset, so both entries were taken from the same class in the same build. |
| `ItemPackageItems` does not exist | No property of that name appears in the 2608.1.1.67 dump under any name. The array on `AItemPackage` is `Items` at `0x578`. |
| **`AkComp + 0x10` is not declaration adjacency** | `AkComp` occupies `0x618`-`0x61F` (2608) and `0x638`-`0x63F` (2607). `ExplodeState` sits at `AkComp_end + 0x8` in both, so **8 unreflected bytes separate them** — at least one intervening native member. They are not adjacent in declaration order. |
| **The two-build agreement carries no adjacency information** | Because the class body translated rigidly, *every* pairwise delta between `ATslProjectile` members is preserved across this build pair — e.g. `TimeTillExplosion - AkComp = 0x20C` and `ExplosionDelay - AkComp = 0x68` in both builds. The `ExplodeState - AkComp = 0x10` delta holding is therefore exactly what the null hypothesis predicts. This is one rigid translation observed once, not two independent confirmations of a local relationship. |
| `EProjectileExplosionStartType` is a distinct concept | `TslGame_struct.h:2792` defines `enum class EProjectileExplosionStartType : uint8_t { NotStart = 0, Impact = 1, Delay = 2, ImpactOrDelay = 3, MAX = 4 }`. It also appears at `0x30` of the config ScriptStruct `F_6f09855369`, beside `ExplosionDelay` and `FireDelay`; `ATslProjectile` holds `ProjectileConfig` (`F_7bc5389157`, `0x128`) at `0x688`. It is a configured **trigger policy** — which condition is permitted to start an explosion — mirrored from projectile configuration, and it is reflected and already reachable. `ExplodeState` is neither reflected nor a policy. Same domain, different field, not a substitute. |
| Code proves the two are distinct and jointly consulted | At `0x0D521121`-`0x0D521139` the impact path tests `ExplodeState == 0` and `StartType ∈ {Impact, ImpactOrDelay}` as **two separate conditions on the same object in the same basic block**, each with its own branch to the same bail-out. A single field cannot be both operands. `0x570` is the static policy set from config; `0x628` is the mutable runtime state. Reading one can never substitute for the other. |
| Width bound from layout | The hole `0x620`-`0x62B` is `0x8` bytes of unreflected space followed by a 4-byte slot at `0x628`-`0x62B`, then `int32 _ab041344dd` at `0x62C`. `ExplodeState` is therefore contained in `[0x628, 0x62C)`, so layout alone permits 1, 2, or 4 bytes. |
| Function boundaries unavailable | `.pdata` in the dumped image is unusable: the exception data directory is zeroed and the `.pdata` section decodes to 5 plausible ascending `RUNTIME_FUNCTION` entries out of roughly 115k. Game-class RTTI is stripped — no `.?AVATslProjectile@@` type descriptor exists. Attribution therefore had to be done per-site by type-consistency checking, not by symbol or function table. |
| **Confirmed consumer site (owner + width)** | `.text` RVA `0x0D521121`: `cmp byte ptr [r14 + 0x628], sil`, with `sil = 0`: on the linear path reaching it the last `esi` definition is `xor esi, esi` at `0x0D520FE0`, and the only later mention is a *use* (`mov qword ptr [rsp + 0x40], rsi`). The guard is therefore **`if (ExplodeState == 0)`**. The access is **byte-width**. The instruction was confirmed by three of four independent run-in offsets converging on the same boundary. |
| `r14` is provably an `ATslProjectile` at that site | Five independent type checks agree. (1) `0x0D52112E`: `mov al, byte ptr [r14 + 0x570]; dec al; test al, 0xfd; jne` accepts exactly `StartType - 1 ∈ {0, 2}`, i.e. `StartType ∈ {1, 3}` = `{Impact, ImpactOrDelay}` — precisely the two `EProjectileExplosionStartType` values that permit an impact-initiated explosion, read at the byte width the enum declares. (2) `[r14 + 0x6D0]`, `[r14 + 0x6D4]` (read by `movss`), and a bit test on `[r14 + 0x6E0]` all fall inside `ProjectileConfig` (`F_7bc5389157`, `0x688`-`0x7AF`). (3) `[r14 + 0x850]` is a dword counter inside `pad_850`. (4) `[r14 + 0x398]` is inside `AActor` (span `0x3F8`). (5) the callee at `0x0D50C8B8`, invoked with `rcx = r14`, reads `[rcx + 0x85D]` (inside `pad_85D[0x3B]`) and `[rcx + 0x4F8]` (`U_c26a503302* _c26a503302`). |
| **Width verdict** | **1 byte.** MSVC emits `cmp dword ptr [...], 0` for a 4-byte state and `cmp byte ptr [...], 0` for a `uint8`-backed one; the confirmed site emits the byte form. This agrees with the reference tree's `byte` typing, which is corroboration only and not itself admissible authority. |
| **Value domain: `0` established** | `0` is the state in which an impact-initiated explosion is still permitted. The impact path is gated on `ExplodeState == 0` **and** on `StartType ∈ {Impact, ImpactOrDelay}` as two separate conditions in the same basic block; a non-zero `ExplodeState` suppresses the path regardless of the configured trigger policy. This is consistent with a lifecycle state whose zero value means "has not yet begun exploding". |
| **Value domain: not enumerated** | A `cmp byte ptr [rcx + 0x628], 1` exists at `0x0D89D449`, at a clean function entry that then conditionally updates a neighbouring unreflected byte at `+0x630`. Its base could not be proved to be an `ATslProjectile`, so it is recorded as suggestive only. No writer with an immediate was attributed to `ATslProjectile` with acceptable confidence. The full value set, and the meaning of each non-zero value, remain **unestablished**. |
| A rejected candidate, recorded to prevent its reuse | Offset-proximity clustering nominated `0x00A7F49A` (`mov byte ptr [rdi + 0x628], r15b`, beside a byte store to `0x570`) as a second width witness. Inspection disqualified it: the same initializer executes `mov byte ptr [rdi + 0x610], 1` and `mov byte ptr [rdi + 0x658], r15b`, but `ATslProjectile` declares a `UAkAudioEvent*` at `0x610` and a `float` at `0x658`. The base is a different class with a coincidentally similar shape. Offset proximity alone is not attribution; every site used here was type-checked before being believed. |

## Decision rule

The byte at `0x628` is owned by `TslGame.TslProjectile`, declared inside that
class's own unreflected hole `0x620`-`0x62B`, and inherited by every
`TslProjectile*` subclass at the same offset. The competing "AirDrop / DeadBox" owner is
rejected on a quantitative test, not on plausibility: the `AItemPackage` family
translated `-0x18` between the two builds while the observed field translated
`-0x20` in lockstep with `ATslProjectile`, and the slots the AirDrop hypothesis
would require are reflected 8-byte pointers in both builds. Confidence is high.
`05-explode-state-authority-route.md` and the `EXPLODE_STATE` half of
`06-specify-both-recipes.md` may proceed on `ATslProjectile` as the owner.

The field is **one byte wide**. The confirmed consumer reads it with a
byte-width compare inside code proved to operate on an `ATslProjectile` by five
independent type checks, the decisive one being a byte read of `0x570` tested
against exactly `{Impact, ImpactOrDelay}`. The `enum-width` half of the blocker
recorded at `src/selected_publication.rs:3220` is therefore answered: one byte.

The **value domain is not** established. Only `0` is known, and only
negatively — it
is the state in which an impact-initiated explosion is still permitted, and any
non-zero value suppresses that path. The number of distinct states, their
encodings, and the transitions between them are unknown. A state-transition
detector still cannot be specified, because a detector must recognise a
*transition*, and only one endpoint of one transition is currently known. Any
recipe that enumerates states now would be assuming its own answer.

`AkComp + 0x10` is a rigid-translation artifact, not a native adjacency. Eight
unreflected bytes lie between the two members, so they are not
declaration-adjacent, and the cross-build agreement is a property of the whole
class body rather than of this pair — every `ATslProjectile` member pair
preserves its delta across 2607.1.2.3 to 2608.1.1.67. The relationship is
therefore weak even as a candidate-generation hypothesis, and it may **never**
become production configuration under `docs/CONTEXT.md`: a numeric
current-build layout embedded in source or configuration, and proximity or
equality to a known value, are named non-authorities. It is validation and
diagnostic metadata only, exactly like `0x628` itself. `UWorld` still offers no
comparable anchor for `TIME_SECONDS`, and nothing here changes that.

To close the value domain, the next session should start from the one confirmed
site rather than re-scanning:

1. **Static, from the confirmed consumer.** `.text` RVA `0x0D521121` is a known
   `ATslProjectile` impact path. Bring up a Ghidra instance so `ghidra-mcp` can
   attach — the 2608.1.1.67 image is already imported at
   `D:\Ghidra Project\TslGame.gpr` as `/current-6A79AC3D/TslGame_dump-process.exe`
   with an analysed database, though the project carries a stale lock from
   2026-08-12 07:40. Define the function containing `0x0D521121`, then take
   Ghidra's cross-references to `+0x628` **within that function's class**. The
   writers reached that way are attributable by construction, which is exactly
   what offset proximity could not deliver. The set of distinct immediates
   stored is the value domain. The callees `0x0D50C8B8` and `0x0D50B374`, both
   invoked with the `this` pointer on the guarded path, are the natural first
   targets; both are heavily obfuscated and want a decompiler rather than a
   linear sweep. Verify `0x0D89D449` (`cmp byte ptr [rcx + 0x628], 1`) the same
   way — if its base is an `ATslProjectile`, `1` joins the domain.
2. **Live bounded reads with Cheat Engine.** Read `+0x628` across live
   `ATslProjectile` instances and watch one through its lifecycle. Read the
   whole `0x620`-`0x62C` window, not just the one byte, so neighbouring native
   state is observed at the same time. This session deliberately did not start
   Cheat Engine: BattlEye (`TslGame_BE`, `BEService`) is running against the
   live client, and attaching a scanner to a protected process carries an
   account-level consequence that belongs to the operator, not to an unattended
   research agent. The running client, PID `34864`, was never opened.

A methodological note for whoever picks this up: offset-proximity clustering is
not attribution in this binary. `0x628` alone has roughly 4000 confirmed
`[base + disp32]` accesses in `.text`, stack frames at `[rsp + 0x628]`
contaminate any window-based search, and one nominated site was disqualified
only by checking that its stores contradicted `ATslProjectile`'s declared member
types. Every site believed here survived that check; treat any new site the same
way.

Nothing in this record may be copied into `pattern-catalog.yaml`,
`offset-selections.yaml`, or `src/`. `EXPLODE_STATE` remains `kind: unresolved`
with `missing_authority: runtime_semantic_discovery` in
`offset-selections.yaml`, which is the correct state until a current-invocation
capture supplies the value.
