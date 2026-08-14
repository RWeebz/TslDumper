# TslGame 2607.1.2.7 dropped-item offset reconciliation

## Scope and method

This is a source-only reconciliation of the eight requested labels against the
reviewed v2607.1.2.7 SDK index and its canonical header rendering. It does not
establish a live pointer transition, decrypt an encrypted field, or decode an
Unreal container. That separation matters: a reflected Property Offset is only
the coordinate of its declared member, not proof that the member can be
traversed ([policy](../CONTEXT.md#L193-L197),
[Property Offset Alias](../CONTEXT.md#L610-L618)).

The checked-in manifest and generated catalog are used only to report the
already-published exact paths; the SDK declarations below are the evidence for
each coordinate. An admissible pinned selection must retain an exact raw
selector path ([ADR 0022](../adr/0022-authority-discriminated-pinned-sdk-index.md#L59-L64)).

### Live process identity

Read-only Cheat Engine checks bound this audit to the currently attached
`TslGame.exe` (PID `34736`): module base `0x7FF7D2810000`, image size
`0x19C66000`, and PE timestamp `0x6A705790`. Those identifiers match the
v2607.1.2.7 snapshot used by the linked SDK declarations. The reads establish
the target image only; they do not turn an unobserved container, table lookup,
or encrypted-pointer transition into a validated runtime edge.

## Owner-qualified candidate graph

The matching declarations form separate branches. Indentation denotes only a
declared member or container element type; `--?>` is intentionally *not* a
validated traversal edge.

```text
TslGame::TslDroppedItemGroupManager::AttachedItems +0x98
  TSet<ADroppedItemGroup*>                         [collection boundary]
    --?> TslGame::DroppedItemGroup                 [no UItem field]
          *a16fe859cf +0x440 -> TslDroppedItemGroupManager*

TslGame::TslDroppedItemGroupManager::*73e7c0d255 +0x148
  TSet<U_3440bb4dea*>                              [collection boundary]
    --?> TslGame::*3440bb4dea::Item +0x890 -> UItem*

TslGame::ItemPackage::Items +0x590
  TArray<UItem*>                                    [separate package branch]

TslGame::DroppedItem::Item +0x470
  TEncryptedObjectPtr<UItem>                        [requires its own decoder]

TslGame::*7c946aadc5::DroppedItemMeshData +0xB0
  TArray<F_2998a3ef09>                              [table-row member]
TslGame::*7c946aadc5::ItemID +0x240 -> FName
TslGame::*7c946aadc5::ItemClass +0x248 -> TSubclassOf<UItem>

TslGame::TslWeapon::AttachedItems +0x878
  TArray<U_c58cf36771*>                             [weapon branch]
```

The manager/group declarations and the opaque-component collection are in the
[canonical header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L576-L589)
and [manager declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L14949-L14959).
The index records those `TSet` members as collection boundaries, rather than
pointer transitions ([index](../../output/2607.1.2.7/sdk-index.json#L803809-L803874)).
The `ItemPackage`, `DroppedItem`, table-row, and weapon declarations are
independently evidenced in their linked rows below.

There is no declaration-backed edge joining these branches. In particular,
neither the fact that a manager holds groups nor the equality of two numeric
member offsets supplies an item-table lookup, a collection decoder, or an
encrypted-pointer decoder.

## Per-label results

| Requested label / value | Exact current declaration(s) | Boundary and label outcome | Publication consequence |
|---|---|---|---|
| `DroppedItemGroup = 0x268` | `TslGame::DroppedItemGroup` is an `AActor` subclass whose own reflected fields start at `+0x430`; its only reference member is the obfuscated `TslDroppedItemGroupManager*` at `+0x440` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L576-L589), [index](../../output/2607.1.2.7/sdk-index.json#L624675-L624745)). | `+0x268` lies in the inherited-object range, not in a declaration owned by `DroppedItemGroup`; no property named `DroppedItemGroup` is a member at that coordinate. | **Omit.** A bare class label and a same-number hit cannot make an exact member selector. The existing group collection is the distinct manager field `TslDroppedItemGroupManager::AttachedItems +0x98`. |
| `ItemPackageItems = 0x590` | `TslGame::ItemPackage::Items`, `TArray<UItem*>`, `+0x590` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L959-L999)). | Exact owner/property/value match, but it is an array header rather than an item pointer. | **Already selected, member only:** `ITEM_PACKAGE_ITEMS` resolves this exact path in the [manifest](../../offset-selections.yaml#L700-L707) and generated [catalog](../../output/2607.1.2.7/selected-offsets.rs#L665-L668). It must not imply array-element traversal. |
| `DroppedItemGroupUItem = 0x890` | `TslGame::*3440bb4dea::Item`, `UItem*`, `+0x890` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L22059-L22075)). The group manager's distinct opaque-element set is `TSet<U_3440bb4dea*>` at `+0x148` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L14949-L14959)). | The number is a real raw object member, but its owner is an opaque component class, **not** `DroppedItemGroup`; reaching an element also crosses an unproven `TSet` boundary. | **Omit for this requested label/chain.** It could only ever be published as the exact opaque-owner member, not renamed as a group member and not as a group-to-item recipe. |
| `AttachedItems = 0x878` | `TslGame::TslWeapon::AttachedItems`, `TArray<U_c58cf36771*>`, `+0x878` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L10199-L10240)). | Exact owner/property/value match for the weapon branch. Other `AttachedItems` declarations exist at other owners and offsets, so the owner qualifier is essential. | **Already selected, member only:** the manifest selects `TslWeapon::AttachedItems` ([manifest](../../offset-selections.yaml#L724-L731)); it is not a dropped-item collection or a `UItem` array. |
| `WeaponAttachmentData = 0x128` | No property named `WeaponAttachmentData` is at `+0x128`. The exact named property is `TslGame::*a5fcd2c01c::WeaponAttachmentData`, `UWeaponAttachmentDataAsset*`, at `+0x260`; its inline `AttachmentData` follows at `+0x268` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_struct.h#L21391-L21400)). `+0x128` on the common item-table row is instead `DropAnimation: FName` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_struct.h#L19420-L19425)). | The requested value is a same-number collision, not an attachment-data property offset. | **Omit.** Do not attach `0x128` to `WeaponAttachmentData`; `+0x260` is a separately-qualified opaque-row member and is not a dropped-item traversal. |
| `ItemTable = 0xB0` | `TslGame::*7c946aadc5::DroppedItemMeshData`, `TArray<F_2998a3ef09>`, is at `+0xB0` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_struct.h#L19391-L19420); [index](../../output/2607.1.2.7/sdk-index.json#L1085710-L1085726)). `UItem` has padding over `+0xB0..+0xF7`, not an item-table member ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L12697-L12713)). | It is a table-row mesh-data array, not a `UDataTable*`, an item-table pointer, or a `DroppedItemGroup` member. | **Omit.** An exact selector for the raw row's `DroppedItemMeshData` would describe only that array field and cannot be named `ItemTable`. |
| `ItemID = 0x240` | `TslGame::*7c946aadc5::ItemID`, `FName`, is at `+0x240`; its adjacent `ItemClass` is `TSubclassOf<UItem>` at `+0x248` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_struct.h#L19444-L19457)). | This is a terminal identifier in a table-row struct, not a member of `UItem`, `ADroppedItem`, or `ADroppedItemGroup`. | **Member-only candidate, omit from the requested chain.** A future selector would have to use the exact raw row owner and preserve the `FName` type; it cannot assert how a live item reaches a row. |
| `DroppedItem = 0x470` | `TslGame::DroppedItem::Item`, `TEncryptedObjectPtr<UItem>`, is at `+0x470` ([header](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L535-L565); [index](../../output/2607.1.2.7/sdk-index.json#L624349-L624365)). | The actual property is named `Item`, and its storage is an encrypted-pointer wrapper, not a raw `UItem*`. | **Member-only candidate, not a raw-pointer/traversal selection.** Any separate publication must use `DroppedItem::Item` and must not claim decoding from this offset alone. |

## Conclusion

The two exact current members already in `offset-selections.yaml` are
`ItemPackage::Items +0x590` and `TslWeapon::AttachedItems +0x878`. No new
manifest selection is justified by this set. The remaining six requested
label/value pairs are either a wrong-owner/same-number collision or would need
to be renamed to their exact raw declaration and kept strictly as a member
coordinate. None supplies the missing collection, table lookup, or
encrypted-pointer transition needed to construct a dropped-item chain.
