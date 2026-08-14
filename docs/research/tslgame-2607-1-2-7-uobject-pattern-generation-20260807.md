# TslGame 2607.1.2.7 UObject pattern-generation evidence

**Status:** Revalidated against the running 6A705790 process and pinned replay
fixtures. This record evaluates the closed `u_object_layout_v1` enumeration
route. Code sites may produce only candidate decoder programs; the joint
GObjects/UObject retained-name probe selects exactly one complete tuple.

## Build and scope

| Field | Value |
| --- | --- |
| User build label | `2607.1.2.7` |
| PE timestamp | `0x6A705790` |
| `SizeOfImage` | `0x19C66000` |
| Imported Ghidra program | `/current-6A705790/TslGame_dump.exe` |
| CE mode | Read-only; no write, allocation, injection, debugger, pause, Lua, or live-function execution |

The two catalog alternatives are one coherent family:

| Catalog ID | Purpose |
| --- | --- |
| `tslgame-uobject-internal-index-consumer-v3` | Exposes the bounded internal-index consumer shared with GObjects. |
| `tslgame-uobject-protected-header-consumer-v3` | Exposes the independently scheduled FName, class, and outer decoder programs. |

## Evidence

| Observation | Result |
| --- | --- |
| CE process/module identity and PE header | PID `34736`, 64-bit `TslGame.exe`; module base `0x7FF7D2810000`, `SizeOfImage` `0x19C66000`, and PE timestamp `0x6A705790`. |
| `tslgame-uobject-internal-index-consumer-v3` bounded scan | One executable match at RVA `0x002A65D3`; it is the same CE-selected GObjects index-guard/storage consumer documented in the GObjects evidence record. |
| `tslgame-uobject-protected-header-consumer-v3` bounded scan | One executable match at RVA `0x045998CC`. |
| Protected-header instruction facts | The selected window first loads `r9+0x10`, `r9+0x0C`, and `r9+0x08`, then applies the structured word decoders. Its surrounding loop separately reads `r9+0x28` and `r9+0x18` and applies the structured class and outer pointer decoders. These are instruction-derived candidate programs, not emitted constants. |
| CE enclosing control flow | CE disassembly shows the selected window in a loop body beginning after the prior comparison branch, and the enclosing body continues through the decoded class/outer checks before returning to its loop. The initially returned CE boundary did not contain the site, so it was not used as evidence. |
| Ghidra static check | Ghidra decompilation at the CE-translated selected address (`0x7FF77CA698CC`) and CE-derived prologue (`0x7FF77CA69768`) both reported no defined function. No Ghidra search, artificial function creation, or substitute static locator was used. |
| Current fixture comparison | `current_uobject_protected_header_6A705790.hex` begins at the live selected protected-header window; `current_20260805_gobjects.hex` begins at the live shared internal-index consumer. |
| Decoder-program replay | `refreshed_protected_header_programs_survive_interleaved_scheduling` validates the decoded word and pointer program shapes from the protected-header fixture. |
| Catalog replay | `repository_uobject_catalog_replays_current_ce_derived_instruction_windows` supplies both current CE-derived fixture windows and requires raw/decoded accounting `(1, 1)` for each UObject catalog entry. |
| Decision | Retain the two existing bounded alternatives without a catalog edit. No field offsets, decoder constants, transforms, or site RVAs are production configuration. |

## Decision rule

The protected-header pattern does not accept a header layout by itself. Both
catalog alternatives enumerate bounded instruction windows; their decoded word
and pointer programs are then composed with every viable GObjects storage
recipe and sampled against retained GNames/GObjects semantics. A zero or
multiple surviving complete tuple remains a typed non-acceptance outcome.

The refreshed replay proves current instruction-window enumeration and decoder
extraction. The existing semantic tuple probe remains the acceptance authority;
this read-only session did not execute decryptors, enumerate live UObject
instances, or promote a decoded candidate into a fixed layout value.
