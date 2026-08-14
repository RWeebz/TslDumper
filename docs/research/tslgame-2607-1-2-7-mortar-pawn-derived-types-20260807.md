# TslGame 2607.1.2.7 `ATslMortarPawn` derived-type audit

## Scope

This note answers the inverse-inheritance question: which reflected classes in
the checked-in canonical SDK derive from `ATslMortarPawn`?  It is limited to
the build `2607.1.2.7` and uses the canonical class declarations plus their
machine-readable SDK index.  It does not use a live process, heuristics based
on asset names, or another build's SDK.

## Result

There are no reflected direct subclasses of `ATslMortarPawn` in this SDK, and
therefore no reflected indirect subclasses either.

`ATslMortarPawn` is itself declared once, with the sole direct base `APawn`:

```text
UObject
  └─ AActor
       └─ APawn
            └─ ATslMortarPawn
```

The declaration records a `0x578` total reflected span and `0x480` inherited
span, so its class-owned extension is `0x480..0x577`.  The corresponding SDK
index entry independently records `cpp_name: ATslMortarPawn`,
`super_cpp_name: APawn`, `super_size: 1152` (`0x480`), and `size: 1400`
(`0x578`).  Sources: `DUMP_CANONICAL/TslGame_classes.h:6565-6567` and
`sdk-index.json:699226-699235`.

The ancestor declarations are likewise direct and single-base: `UObject` has
no base clause, `AActor : UObject`, and `APawn : AActor`.  Sources:
`DUMP_CANONICAL/CoreUObject_classes.h:186-192`,
`DUMP_CANONICAL/Engine_classes.h:6-8`, and
`DUMP_CANONICAL/Engine_classes.h:1274-1276`.

## Exhaustive descendant check

Two independent searches were run over the canonical build artifacts.

| Corpus | Exact search | Result |
| --- | --- | --- |
| 841 `DUMP_CANONICAL/*_classes.h` headers | `\\b(struct|class)\\s+\\w+\\s*:\\s*(public\\s+)?ATslMortarPawn\\b` | zero direct-base declarations |
| `sdk-index.json` class records | `"super_cpp_name": "ATslMortarPawn"` | zero class records |

The broader canonical-header token search for `\\bATslMortarPawn\\b` produced
one result only: the class's own `struct ATslMortarPawn : APawn` declaration
at `DUMP_CANONICAL/TslGame_classes.h:6567`.  This rules out a separately
rendered canonical class declaration that names it as a base.

An indirect descendant would require some reflected class to be a direct
descendant of `ATslMortarPawn` at the first edge below it.  Since both the
declaration corpus and SDK index have zero such first edges, this build has no
reflected indirect descendants.

## What this does and does not establish

- It establishes the entire reflected `UClass` descendant set rooted at
  `ATslMortarPawn` in the captured SDK is empty.  It is not an intermediate
  reflected base for a vehicle, weapon, or Blueprint class in this build.
- The vehicle-, weapon-, seat-, and spring-arm-related members remain
  composition on `ATslMortarPawn`, not evidence of inheritance; they are
  declared as members after the `: APawn` base clause.  Source:
  `DUMP_CANONICAL/TslGame_classes.h:6567-6588`.
- This static corpus cannot prove or disprove an ABI-only native C++ mix-in
  that Unreal reflection does not render as a `UClass` superclass.  Such a
  mix-in is outside both the class-header and `super_cpp_name` evidence used
  here.

For the current SDK-based mortar investigation, the useful conclusion is that
any receiver validated as exact `ATslMortarPawn` should use its own
`0x480..0x577` extension and the `APawn`/`AActor` ancestor ranges.  There is no
derived reflected type whose extra fields can explain a different mortar-pawn
layout.

## Read-only live reverse-super check

Cheat Engine also scanned the current process for the live
`ATslMortarPawn` `UClass` pointer as a qword. A reflected subclass would store
that pointer at its own `UStruct::Super` member (`UClass + 0x38`), as verified
by the direct mortar-to-`APawn` link. The scan produced two references, both in
the `TslGame.exe` module's pointer-table region, and no heap address consistent
with a `UClass` header. The module entries are registry/table references to the
mortar class, not reverse `Super` links.

Thus the current process agrees with the canonical SDK: zero live reflected
subclasses were found. The observed addresses are session-only research
evidence and are not emitted as offsets or selectors.
