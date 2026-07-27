# TslGame build-pinned live acceptance — 2026-07-27

## Scope

This note records the elevated live acceptance evidence for the reviewed
build-pinned SDK route after runtime layout hardening and canonical-name overlay
publication. It does not authorize the semantic-discovery route or GWorld.

## Stable build identity

The attached process reported:

| Field | Observed |
|---|---:|
| PID | `4336` |
| module base | `0x00007FF61B140000` |
| PE timestamp | `0x6A59CC87` |
| `SizeOfImage` | `0x19CE9000` |
| `.text` RVA / size | `0x1000` / `0x0F137000` |
| `.text` SHA-256 | `2B52764E4C4AC70585E1424BF7C4961C0E921BA881076437B1D54C324F093716` |

The runtime base and full mapped-image hash are invocation-local. Two elevated
dumps from the earlier invocation had full SHA-256
`F2C10E17825D857D3D098398A922AF41800B67E3E0C35FA8751EDF7DFF7689C9`, while
the reviewed static dump had full SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.
The complete `.text` bytes matched. ADR 0021 therefore makes the stable code
fingerprint, not the mutable mapped image, the third build-identity component.

## Locator and runtime-decrypt evidence

The reviewed bounded AOBs remained the authority for XeDecrypt, GNames, and
GObjects. In the successful invocation:

- the XeDecrypt AOB decoded routine storage RVA `0x1047DA28`;
- that storage resolved to runtime function `0x00007FF47F552423`;
- its RIP-relative key resolved to `0x00007FF47F560614`;
- bounded instruction decoding found the current terminal return and keyed
  preparation produced a 44-byte callable buffer; and
- the GObjects locator and its `+8` count companion closed to array
  `0x000002659AFE0000` with `226,912` slots.

The preceding invocation resolved the same XeDecrypt storage pattern to
function `0x00007FF4F05E0B91` and produced a 40-byte prepared routine. The
working sibling `external/src/game/decrypt.rs` independently reported the same
function and key as Dumper for PID 4336. These observations confirm that the
storage locator and decoded runtime routine shape matter; neither image base,
absolute function address, nor fixed copied length is stable authority.

GWorld remains outside the build-pinned SDK route. It must continue to come
from the explicit semantic-discovery route and its reviewed Pattern Catalog;
this acceptance does not promote a pinned GWorld address.

## Reflection safety evidence

The initial capture exposed two safety-policy defects rather than decrypt
failures:

1. the 128-node link limit was applied once across every sampled owner instead
   of independently to each link chain; and
2. one live `UStruct.Children` chain at owner `0x0000026590B973C0` contained
   204 distinct nodes before terminating at null.

Cheat Engine traversed that chain read-only from head `0x0000026599273890` to
last node `0x000002659925BF00`: 204 nodes, null terminal, no cycle. The policy is
now a per-chain ceiling of 256. Tests retain rejection for cycles and for a
257th node.

## Successful elevated acceptance

PowerShell 7 launched `target/debug/dumper.exe run --output output-pinned` with
Run as administrator. The command exited `0` and transactionally published:

| Result | Count |
|---|---:|
| names reported / accepted | `1,145,999` / `1,145,555` |
| objects reported / accepted | `226,912` / `226,912` |
| fixed object / aggregate / property sanity samples | `16` / `8` / `16` |
| reflection omissions | `386` |
| complete GNames / GObjects walks | `1` / `1` |

The managed output contains 917 raw SDK headers, 917 canonical companion
headers, `canonical-name-overlay.json`, `NamesDump.txt`, and `ObjectsDump.txt`.
As required for the build-pinned route, no `sdk-index.json` was emitted.
