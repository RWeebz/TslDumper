# TslGame v2607.1.2.7 PhysX storage CE/Ghidra assessment

Date: 2026-08-06

## Question

Does the requested `PhysxSDK = 0x11992F48` coordinate have sufficient
current-build evidence to become an authoritative selected offset?

## Evidence scope

This is read-only research. Cheat Engine MCP was used only for process/module
enumeration, bounded memory reads, memory-protection inspection, and a bounded
direct-reference search. Ghidra MCP was used only against the current local
static program `/current-6A705790/TslGame_dump.exe`; no labels, types, or
references were written back to it.

The attached `TslGame.exe` module's PE header reports timestamp `0x6A705790`
and `SizeOfImage 0x19C66000`, matching the v2607.1.2.7 semantic
[SDK index](../../output/2607.1.2.7/sdk-index.json). The opened Ghidra program
reports the same image size and the expected static dump path.

## Live CE observations

At `TslGame.exe + 0x11992F48`, Cheat Engine read one non-null QWORD that points
to a live heap object. The cell's page was readable, writable, and executable;
the pointee starts with a module `.rdata` vtable pointer. These observations
classify the coordinate as a live native-object **storage cell**, not a member
offset or an object value.

Cheat Engine's bounded direct-reference search (limit 100) returned no direct
x64 instruction reference to the live storage address. The pointer value is
invocation-local and must not be used as a signature, selector, or persisted
constant.

## Static Ghidra observations

The same RVA maps to `DAT_7ff78de62f48` in the opened static program. Ghidra
finds 22 static cross-references: one cleanup path reads the value, invokes its
first virtual slot when non-null, and clears the cell; the remaining references
are readers. A sampled reader dereferences a field at `+0x50`, but the program
has no symbols or strings that establish a PhysX-specific role. The static
data item remains an undefined QWORD.

## Decision

Do **not** add `PHYSX_SDK` (or the pasted `PhysxSDK`) to
`offset-selections.yaml`. The evidence proves only an untyped module storage
cell whose runtime pointee is polymorphic. It does not uniquely prove a PhysX
SDK role, an approved pointer rule, or the required current-invocation native
semantic provenance. The manifest's exact-path selector model cannot express
this native global without a new reviewed runtime-discovery record and tests.

This is consistent with the repository's closed offset-authority policy
([CONTEXT](../CONTEXT.md#L47-L84),
[ADR 0009](../adr/0009-runtime-semantic-offset-authority.md#L111-L182)) and
the prior v2607.1.2.7 owner/type audit
([audit](sdk-2607.1.2.7-requested-offset-authority-20260806.md#L70-L180)).
