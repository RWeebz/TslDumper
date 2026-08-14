# TslGame 2608.1.1.67 UWorld::TimeSeconds consumer-site evidence

**Status:** Grammar viable. Two independent enclosing code sites each yield a
single bounded match across four consecutive TslGame images, and both decode the
same native displacement in every image. A decoded displacement identifies a
layout candidate only; live semantic acceptance remains the authority. This
record also corrects the displacement premise the ticket was opened with: in
this build `0x9A0` is `UWorld::RealTimeSeconds`, not `UWorld::TimeSeconds`.

## Build and scope

| Field | Value |
| --- | --- |
| User build label | `2608.1.1.67` |
| PE timestamp | `0x6A79AC3D` |
| `SizeOfImage` | `0x1A3CB000` |
| Preferred `ImageBase` | `0x7FF6CFBC0000` |
| Executable sections scanned | `.text` RVA `0x00001000` size `0x0F798000` (`0x60000020`); `.pubg0` RVA `0x12D00000` size `0x058E9000` (`0x68000060`) |
| Analysed image | `target/version-refresh-2608.1.1.67/TslGame_dump.exe` (raw offset == RVA) |
| Instrument mode | Read-only; no write, allocation, injection, debugger, breakpoint, pause, Lua, or live-function execution. No process was opened or attached. |

The image identity matches `output/2608.1.1.67/selected-offsets-provenance.json`
(`timestamp 0x6A79AC3D`, `image_size 0x1A3CB000`) exactly, so the scanned bytes
are the same mapped image a Cheat Engine `+X` module scan would traverse.

**Instrument null result.** The Cheat Engine MCP bridge was unreachable for the
whole session (`ping` -> `Cheat Engine Bridge (v12/v99 pipe) is not reachable`);
host process enumeration confirms no Cheat Engine process is running.
`ghidra-mcp list_instances` returned an empty instance set. Neither instrument
was started: attaching Cheat Engine to a running BattlEye-protected title is not
a read-only act and was not authorised by this ticket. The two live TslGame PIDs
(`34864`, `41592`) were therefore never opened, and no live evidence of any kind
was taken. All findings below are static, over the repository's own
identity-matched process dumps, and are replayable from those files alone.

Corroborating images used for cross-build survival, all verified by PE header:

| PE timestamp | `SizeOfImage` | Label | Path |
| --- | --- | --- | --- |
| `0x6A57791B` | `0x1A61E000` | unlabelled prior pinned | `output/TslGame_dump.6A57791B.E3D28B90.previous.exe` |
| `0x6A59CC87` | `0x19CE9000` | unlabelled prior pinned | `.scratch/runtime-layout-hardening-and-canonical-name-overlay/TslGame_process_admin_dump.exe` |
| `0x6A6366E0` | `0x19E44000` | `2607.1.2.3` | `target/version-refresh-6A6366E0/TslGame_dump.exe` |
| `0x6A79AC3D` | `0x1A3CB000` | `2608.1.1.67` | `target/version-refresh-2608.1.1.67/TslGame_dump.exe` |

## Evidence

| Observation | Result |
| --- | --- |
| Naive accessor shape is unusable | `F3 0F 10 ?? ?? ?? ?? ?? C3` (`movss xmm, [reg+disp32]; ret`) matches 743 times in the 2608 executable regions; the single-register form `F3 0F 10 80 ?? ?? ?? ?? C3` matches 59 times and the bare `F3 0F 10 80 ?? ?? ?? ??` form 940 times. The register-agnostic float self-increment pair `F3 0F 58 ?? ?? ?? ?? ?? F3 0F 11 ?? ?? ?? ?? ??` matches 2112 times. None of these can locate a member. |
| The displacement itself is not distinctive | 357 instructions in the 2608 executable regions carry a memory operand with literal displacement `0x9A0`; 86 of those are scalar-float operations. Sibling displacements `0x9A4`/`0x9A8`/`0x9AC` are separately populated by unrelated structures. A displacement-first search cannot isolate `UWorld`. |
| The hypothesised adjacent sibling run does not exist | The four UE time members are **not** contiguous in either build. In 2608 they sit at `0x158`, `0x2DC`, `0x310`, `0x9A0`, `0x9DC`; in 2607.1.2.3 at `0x2F0`, `0x86C`, `0x9A0`, `0x9A8`, `0xAB0`. The `TimeSeconds`/`RealTimeSeconds`/`DeltaTimeSeconds`/`AudioTimeSeconds` "one adjacent run" site shape the ticket proposed is absent. Two of the four-adjacent-displacement runs that do exist near `0x9A0` belong to unrelated structures (for example RVA `0x00348142`, a console-variable-clamped settings block whose next store is a 16-byte `movdqu` across `0x9B0`, which would overwrite `UWorld::NetDriver`). |
| `UWorld::Tick` located and roles assigned | RVA `0x00314E49` is the `UWorld::Tick` time-commit run. Role assignment is three-way consistent with the UE declaration comments: `[rdi+0x9A0]` is advanced unconditionally by the raw delta (`RealTimeSeconds`: not paused, not dilated); `[rdi+0x310]` is advanced by the raw delta behind a pause gate (`AudioTimeSeconds`); `[rdi+0x2DC]` receives the `FixupDeltaSeconds` return (`DeltaTimeSeconds`); `[rdi+0x158]` is advanced unconditionally by the dilated/clamped delta (`UnpausedTimeSeconds`); `[rdi+0x9DC]` is advanced by the dilated/clamped delta behind the same pause gate (`TimeSeconds`: paused, dilated/clamped). |
| Independent corroboration from a render-time site | RVA `0x0CECE63B` is a `UWorld::TimeSince(LastRenderTime)` helper floored by `DeltaTimeSeconds`: `movss xmm0,[rax+0x9DC]; subss xmm0,[rbx+0x14E0]; maxss xmm0,[rax+0x2DC]`. This reaches `TimeSeconds` and `DeltaTimeSeconds` through a completely different call path from `Tick` and agrees with it. |
| Third corroboration from the wrapper census | The `UGameplayStatics`-style world-getter shape `48 85 C0 74 ?? F3 0F 10 80 ?? ?? ?? ??` matches 75 times in 2608 across 51 distinct displacements. `0x9DC` is the most frequent (8 occurrences), ahead of `0x9A0` (3) and `0x2DC` (2), which is the expected ranking for `GetTimeSeconds` against its siblings. Individually these wrappers are not locators — 51 distinct displacements over 75 matches is a census, not a grammar. |
| Byte congruence of the `Tick` run across builds | The 129-byte window at 2608 RVA `0x00314E49` and 2607.1.2.3 RVA `0x0033253F` are 82.3% byte-identical. Every one of the 23 differing byte positions is an encoded operand: the low two bytes of eight `disp32` fields, the REX prefix of two register-allocation-dependent instructions (`45`/`40` on `test`, `48`/`49` on `mov rcx, rsi`/`mov rcx, r14`), and the `rel32` of one `call`. No fixture byte differs. |
| Candidate G1 bounded match count | 1 match in each of the four images, all in `.text`; zero in `.pubg0`. |
| Candidate G2 bounded match count | 1 match in each of the four images, all in `.text`; zero in `.pubg0`. |
| G1 and G2 agree in every image | Two structurally unrelated grammars decode identical `TimeSeconds` and `DeltaTimeSeconds` displacements in all four images (table below). Neither was tuned to the other. |
| Ticket premise correction | `0x9A0` is `UWorld::RealTimeSeconds` in 2608.1.1.67 and `UWorld::TimeSeconds` in 2607.1.2.3. It is a stale carry-forward. Because `RealTimeSeconds` and `TimeSeconds` diverge only under pause and time dilation, an unpaused, undilated live observation cannot separate them, which is precisely how such a carry-forward survives eyeball validation. |
| `0x954` unreconciled | `0x954` is not `TimeSeconds`, `RealTimeSeconds`, `AudioTimeSeconds`, `DeltaTimeSeconds`, or `UnpausedTimeSeconds` in any of the four available images. In 2607.1.2.3 no float site at `0x954` shows a credible `UWorld` base-register correlation. The 2607.1.2.7 image (`0x6A705790`) is not present in this workspace and was not checked. |
| Reflection reachability unchanged | In 2608 both `0x9A0` and `0x9DC` fall inside reflection holes — `char pad_918[0xA0]` (`0x918`-`0x9B7`) and `char pad_9C0[0x78]` (`0x9C0`-`0xA37`) respectively in `output/2608.1.1.67/DUMP/Engine_classes.h`. The parent map's conclusion that neither is reachable by GObjects reflection stands for the corrected displacement too. |

### Decoded displacements per image

Research evidence only. These values may not generate, rank, select, or fill a
production candidate, and may not be embedded in source or configuration.

| PE timestamp | Label | G1 `TimeSeconds` | G2 `TimeSeconds` | G1 `DeltaTimeSeconds` | G2 `DeltaTimeSeconds` | G1 `RealTimeSeconds` |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `0x6A57791B` | prior pinned | `0x244` | `0x244` | `0xA90` | `0xA90` | `0x8D0` |
| `0x6A59CC87` | prior pinned | `0x888` | `0x888` | `0x238` | `0x238` | not decoded |
| `0x6A6366E0` | `2607.1.2.3` | `0x9A0` | `0x9A0` | `0x86C` | `0x86C` | `0xAB0` |
| `0x6A79AC3D` | `2608.1.1.67` | `0x9DC` | `0x9DC` | `0x2DC` | `0x2DC` | `0x9A0` |

The displacements are wholly unrelated build to build. That is the property a
locator must have: the grammar is stable, the number it yields is not.

### Candidate G1 — `UWorld::Tick` game-time commit run

```
0F 28 F8 F3 0F 11 BF ?? ?? ?? ?? 0F 28 C8 F3 0F 58 8F ?? ?? ?? ?? F3 0F 11 8F ?? ?? ?? ?? ?? 84 F6 75 ?? 0F 28 C8 F3 0F 58 8F ?? ?? ?? ?? F3 0F 11 8F ?? ?? ?? ??
```

54 bytes. Encodes `DeltaTimeSeconds = GameDeltaSeconds; UnpausedTimeSeconds +=
GameDeltaSeconds; if (!IsPaused()) TimeSeconds += GameDeltaSeconds;`.

| Wildcard bytes | Operand it covers | Why it is an operand, not a fixture |
| --- | --- | --- |
| 7-10 | `disp32` of `movss [world+d], xmm` | The `DeltaTimeSeconds` displacement — the value being discovered. |
| 18-21, 26-29 | `disp32` of the `UnpausedTimeSeconds` load/store pair | Same displacement twice; a decoder must require equality. |
| 30 | REX prefix of `test r/m8, r8` | Register allocation for the pause flag: `0x45` (`r14b`) in 2608, `0x40` (`sil`) in 2607.1.2.3. |
| 34 | `rel8` of `jne` | Guarded-block size; `0x13` in every image observed, but it is a branch operand. |
| 42-45, 50-53 | `disp32` of the `TimeSeconds` load/store pair | The value being discovered; a decoder must require the two to be equal. |

Fixture bytes retained: the `F3 0F 11` / `F3 0F 58` / `F3 0F 11` scalar-float
opcode triplets, the two `0F 28` `movaps` register copies that stage the shared
delta, the `84 F6` self-test, and the `75` conditional. These encode the shape of
the commit run and contain no address, layout, or resolved value.

A register-agnostic variant that additionally wildcards every ModRM byte:

```
0F 28 ?? F3 0F 11 ?? ?? ?? ?? ?? 0F 28 ?? F3 0F 58 ?? ?? ?? ?? ?? F3 0F 11 ?? ?? ?? ?? ?? ?? 84 ?? 75 ?? 0F 28 ?? F3 0F 58 ?? ?? ?? ?? ?? F3 0F 11 ?? ?? ?? ?? ??
```

still matches exactly once in 2608.1.1.67 and once in 2607.1.2.3, so uniqueness
does not depend on the compiler's register choices. This is the preferred form.

### Candidate G2 — `UWorld::TimeSince` render-time floor

```
F3 0F 10 80 ?? ?? ?? ?? F3 0F 5C 83 ?? ?? ?? ?? F3 0F 5F 80 ?? ?? ?? ?? EB 03 0F 57 C0
```

29 bytes. Encodes `Max(World->TimeSeconds - this->LastRenderTime,
World->DeltaTimeSeconds)` with the null-`World` zero branch.

| Wildcard bytes | Operand it covers | Why it is an operand, not a fixture |
| --- | --- | --- |
| 4-7 | `disp32` of `movss xmm0, [world+d]` | The `TimeSeconds` displacement. |
| 12-15 | `disp32` of `subss xmm0, [this+d]` | The owning component's `LastRenderTime` displacement. |
| 20-23 | `disp32` of `maxss xmm0, [world+d]` | The `DeltaTimeSeconds` displacement. |

Fixture bytes retained include the ModRM bytes `80` and `83`, which pin the two
base registers to `rax` and `rbx`. Those are register-allocation artefacts that
happened to hold across all four images; they are the weakest part of this
grammar and are the reason G2 is proposed as a corroborator, not as the primary.
The `EB 03 0F 57 C0` tail encodes the null-`World` branch and is genuine shape.

### Defensible `max_matches`

Both grammars produce exactly one match in four consecutive images. A ceiling of
`4` is defensible for either: it follows the existing catalog precedent for
narrow reflection locators, leaves headroom for one duplicated inline expansion,
and is tight enough that a degenerate rescan cannot pass. A ceiling of `1` would
be tighter still but converts any future inlining duplicate into a hard locator
failure rather than a candidate set the live validator can resolve.

### What a decoder must extract

For G1: the five `disp32` fields at fixed byte offsets 7, 18, 26, 42, 50; assert
`field[18] == field[26]` and `field[42] == field[50]`; emit `field[42]` as the
`TimeSeconds` candidate and `field[7]` as the `DeltaTimeSeconds` candidate.
For G2: the three `disp32` fields at offsets 4, 12, 20; emit `field[4]` as the
`TimeSeconds` candidate and `field[20]` as `DeltaTimeSeconds`. In both cases the
decoder canonicalises to a displacement candidate set and stops. It must not
select, rank, or prefer, and the byte offsets are structural positions inside a
matched instruction run, not a match index or scanner order.

## Decision rule

The site set is enumerable and the grammar is stable, so the pattern route is
open for `TIME_SECONDS`. Ticket 04 may specify a `pattern-catalog.yaml` entry
built on the register-agnostic G1 form with `max_matches: 4`, decoded to a
displacement candidate set, with G2 available as an independent second
enumerator. No displacement in this record may enter that entry, its decoder, or
any manifest.

One structural gap must be closed before the route is accepted. Both grammars
produce a *single* candidate, so the ADR 0010 bootstrap requirement of "decoded
candidates plus exactly-one live semantic validation" cannot be satisfied by
selecting among candidates — there is nothing to select between. The live step
must therefore be an independent acceptance test, not a disambiguation: read the
candidate displacement from a retained `/Script/Engine.World` instance and
require that it behaves as `TimeSeconds` and not as its neighbours. The evidence
above gives that test its discriminator: `TimeSeconds` is pause-gated and
dilation-scaled, `RealTimeSeconds` is neither. A capture that only observes an
unpaused, undilated world cannot tell them apart, and this ticket found exactly
that failure already latent in the premise — `0x9A0` was carried from
2607.1.2.3, where it was `TimeSeconds`, into 2608.1.1.67, where it is
`RealTimeSeconds`. Publishing a number that passes a monotonic-float check is
not the same as publishing `TimeSeconds`.

The remaining caveat is forward fragility rather than uniqueness. G1's fixed
length assumes the pause flag continues to occupy a register whose `test`
encoding needs a REX prefix; if a future build allocates a low byte register the
three-byte `?? 84 F6` slot becomes two bytes and the pattern silently stops
matching. That is the correct failure mode under the current-invocation model —
a locator miss leaves the prior artifact set unchanged — but it means this
recipe is re-derivable, not permanent, and the note above is the derivation
procedure to repeat.
