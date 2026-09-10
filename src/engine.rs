//! Decoder/layout IR plus explicitly test-only historical engine oracles.
//!
//! Locator byte windows were verified against `output/TslGame_dump.exe`
//! (PE timestamp `0x6A57791B`, image size `0x1A61E000`) on 2026-07-17.
//! They intentionally describe only the current supported build.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleIdentity {
    pub timestamp: u32,
    pub image_size: u32,
}

impl std::fmt::Display for ModuleIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "PE timestamp 0x{:08X}, image size 0x{:08X}",
            self.timestamp, self.image_size
        )
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetExtraction {
    RipRelative32 {
        displacement_offset: usize,
        instruction_end_offset: usize,
    },
    RelativeCallThenRipRelative32 {
        call_displacement_offset: usize,
        call_instruction_end_offset: usize,
        target_displacement_offset: usize,
        target_instruction_end_offset: usize,
    },
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocatorDefinition {
    pub name: &'static str,
    pub pattern: &'static str,
    pub extraction: TargetExtraction,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XeDecryptDefinition {
    pub locator: LocatorDefinition,
    pub keyed_data_rva: u32,
    pub secondary_keyed_data_rva: u32,
    pub shellcode_size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordTransform32 {
    pub xor_before: u32,
    pub complement: bool,
    pub add_before_rotate: u32,
    pub rotate_right_1: u32,
    pub add_between: u32,
    pub rotate_right_2: u32,
    pub final_xor: u32,
}

impl WordTransform32 {
    pub fn decrypt(self, value: u32) -> u32 {
        let mut value = value ^ self.xor_before;
        if self.complement {
            value = !value;
        }
        value = value.wrapping_add(self.add_before_rotate);
        value = value.rotate_right(self.rotate_right_1 % 32);
        value = value.wrapping_add(self.add_between);
        value = value.rotate_right(self.rotate_right_2 % 32);
        value ^ self.final_xor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitTransform64 {
    pub low: WordTransform32,
    pub high: WordTransform32,
}

impl SplitTransform64 {
    pub fn decrypt(self, value: u64) -> u64 {
        self.low.decrypt(value as u32) as u64
            | ((self.high.decrypt((value >> 32) as u32) as u64) << 32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GNamesRootStep {
    pub transform: SplitTransform64,
    pub dereference_after: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GNamesXeStep {
    pub key: u32,
    pub secondary: bool,
    pub dereference_after: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GNamesXeKey {
    pub key: u32,
    pub secondary: bool,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GNamesDefinition {
    pub locator: LocatorDefinition,
    pub chunk_size: u32,
    pub chunks_offset: u64,
    pub element_count_offset: u64,
    pub chunk_count_offset: u64,
    pub count_width: u8,
    pub counts_encrypted: bool,
    pub chunks_xe_key: Option<GNamesXeKey>,
    pub element_count_xe_key: Option<GNamesXeKey>,
    pub chunk_count_xe_key: Option<GNamesXeKey>,
    pub entry_header_xe_key: Option<GNamesXeKey>,
    pub root_pointer_dereferences: u8,
    pub root_xe_steps: Vec<GNamesXeStep>,
    pub root_steps: Vec<GNamesRootStep>,
    pub entry_xe_keys: Vec<u32>,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GObjectsDefinition {
    pub locator: LocatorDefinition,
    pub count_delta: i32,
    pub array_xe_key: u32,
    pub array_xe_secondary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BitMix32 {
    pub xor_key: u32,
    pub rotate_right: u32,
    pub shift_left: u32,
    pub left_mask: u32,
    pub shift_right: u32,
    pub right_mask: u32,
    pub final_xor: u32,
}

impl BitMix32 {
    pub fn decrypt(self, value: u32) -> u32 {
        let value = value ^ self.xor_key;
        value.rotate_right(self.rotate_right % 32)
            ^ ((value.wrapping_shl(self.shift_left) & self.left_mask)
                | (value.wrapping_shr(self.shift_right) & self.right_mask))
            ^ self.final_xor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BitMix64 {
    pub xor_key: u64,
    pub rotate_right: u32,
    pub shift_left: u32,
    pub left_mask: u64,
    pub shift_right: u32,
    pub right_mask: u64,
    pub final_xor: u64,
}

impl BitMix64 {
    pub fn decrypt(self, value: u64) -> u64 {
        let value = value ^ self.xor_key;
        value.rotate_right(self.rotate_right % 64)
            ^ ((value.wrapping_shl(self.shift_left) & self.left_mask)
                | (value.wrapping_shr(self.shift_right) & self.right_mask))
            ^ self.final_xor
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UObjectTransforms {
    pub internal_index: Option<BitMix32>,
    pub class: Option<BitMix64>,
    pub class_low: Option<BitMix32>,
    pub class_high: Option<BitMix32>,
    pub name: Option<BitMix64>,
    pub name_low: Option<BitMix32>,
    pub name_high: Option<BitMix32>,
    pub name_index_high: bool,
    /// The companion encrypted word is an independent GNames candidate, not
    /// an FName instance number. Current PUBG builds use this for OBJECT_ID_2.
    pub name_secondary_index: bool,
    pub outer: Option<BitMix64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyOffsetEncoding {
    #[default]
    Plain,
    AddressSelectedMixV1,
    /// Build 0x6AA24AEC: same 50-case address-selected family as
    /// `AddressSelectedMixV1`, but the cipher word is assembled from four
    /// scattered UProperty bytes (+0x39, +0x38, +0x58, +0x68, low byte first),
    /// the selector is derived from `property_address + 0x48`, and all fifty
    /// per-case transforms were re-transcribed from this build's dispatch.
    AddressSelectedMixV2,
    /// A bounded current-invocation `UProperty::SetupOffset` instruction
    /// program supplies the selector, scattered storage bytes, and inverse
    /// transform while the attached SDK Snapshot is captured.
    AddressSelectedCodeV1,
}

/// A typed pointer transition. Root and nested-item transitions carry their
/// own value so an accepted Xenuine registry root can never imply that an
/// `FUObjectItem::Object` member is encrypted the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PointerDecoding {
    Raw,
    Xe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<u32>,
        secondary: bool,
    },
}

impl PointerDecoding {
    pub fn decode(self, decrypt: &impl crate::decrypt::PointerDecrypt, raw: u64) -> u64 {
        match self {
            Self::Raw => raw,
            Self::Xe {
                key: Some(key),
                secondary,
            } => decrypt.decrypt_ptr_with_key_slot(u64::from(key), raw, secondary),
            Self::Xe {
                key: None,
                secondary: _,
            } => decrypt.decrypt_ptr(raw),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotIdentityWidth {
    U32,
    U64,
}

/// Optional item identity evidence. The current accepted build deliberately
/// leaves this absent until serial lifecycle semantics are proven.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsSlotIdentity {
    pub member_offset: u64,
    pub width: SlotIdentityWidth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsItemLayout {
    pub stride: u64,
    pub object_pointer_offset: u64,
    pub object_pointer: PointerDecoding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_identity: Option<GObjectsSlotIdentity>,
}

impl GObjectsItemLayout {
    pub const fn raw(stride: u64, object_pointer_offset: u64) -> Self {
        Self {
            stride,
            object_pointer_offset,
            object_pointer: PointerDecoding::Raw,
            slot_identity: None,
        }
    }

    pub fn validate(self) -> anyhow::Result<Self> {
        if self.stride < 8
            || self
                .object_pointer_offset
                .checked_add(8)
                .is_none_or(|end| end > self.stride)
        {
            anyhow::bail!(
                "invalid GObjects item geometry: stride=0x{:X}, object pointer offset=0x{:X}",
                self.stride,
                self.object_pointer_offset,
            );
        }
        if self.slot_identity.is_some() {
            anyhow::bail!(
                "GObjects slot identity is unsupported until serial width and lifecycle semantics are proven"
            );
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ue4Layout {
    pub gnames_chunks: u64,
    pub uobject_size: usize,
    pub uobject_internal_index: u64,
    pub uobject_class: u64,
    pub uobject_name_number: u64,
    pub uobject_name_index: u64,
    pub uobject_outer: u64,
    pub uobject_decrypt: UObjectTransforms,
    pub ufield_next: u64,
    pub ustruct_children: u64,
    pub ustruct_child_properties: u64,
    pub ustruct_properties_size: u64,
    pub ustruct_min_alignment: u64,
    pub ustruct_super: u64,
    pub uproperty_array_dim: u64,
    pub uproperty_element_size: u64,
    pub uproperty_flags: u64,
    pub uproperty_offset: u64,
    pub uproperty_offset_encoding: PropertyOffsetEncoding,
    pub uproperty_type_data: u64,
    pub uproperty_type_data_2: u64,
    pub bool_byte_offset: u64,
    pub bool_byte_mask: u64,
    pub bool_field_mask: u64,
    pub uenum_names: u64,
    /// Byte offset of the plain name index inside each UEnum name/value pair.
    pub uenum_name_index: u64,
    pub ufunction_flags: u64,
}

impl Default for Ue4Layout {
    fn default() -> Self {
        Self {
            gnames_chunks: 0x10,
            uobject_size: 0x30,
            uobject_internal_index: 0x08,
            uobject_class: 0x10,
            uobject_name_number: 0x1C,
            uobject_name_index: 0x20,
            uobject_outer: 0x28,
            uobject_decrypt: UObjectTransforms::default(),
            ufield_next: 0x30,
            ustruct_children: 0x38,
            ustruct_child_properties: 0x40,
            ustruct_properties_size: 0x58,
            ustruct_min_alignment: 0x5C,
            ustruct_super: 0x60,
            uproperty_array_dim: 0x38,
            uproperty_element_size: 0x3C,
            uproperty_flags: 0x40,
            uproperty_offset: 0x4C,
            uproperty_offset_encoding: PropertyOffsetEncoding::Plain,
            uproperty_type_data: 0x70,
            uproperty_type_data_2: 0x78,
            bool_byte_offset: 0x70,
            bool_byte_mask: 0x72,
            bool_field_mask: 0x73,
            uenum_names: 0x40,
            uenum_name_index: 0,
            ufunction_flags: 0xB0,
        }
    }
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDefinition {
    pub evidenced_module: ModuleIdentity,
    pub xe_decrypt: XeDecryptDefinition,
    pub gnames: GNamesDefinition,
    pub gobjects: GObjectsDefinition,
    pub item_layout: GObjectsItemLayout,
    pub layout: Ue4Layout,
}

#[cfg(test)]
pub fn current_engine() -> EngineDefinition {
    let gobjects_prefix = "48 6B DE 70 4C 8B 7C 24 20 4D 8B 37 42 83 7C 33 04 00 0F 84 ?? ?? ?? ?? 4A 63 3C 33 85 FF 0F 88 ?? ?? ?? ?? 3B 3D ?? ?? ?? ?? 0F 8D ?? ?? ?? ?? 4C 8B 0D ?? ?? ?? ??";
    EngineDefinition {
        evidenced_module: ModuleIdentity {
            timestamp: 0x6A57_791B,
            image_size: 0x1A61_E000,
        },
        xe_decrypt: XeDecryptDefinition {
            locator: LocatorDefinition {
                name: "XeDecrypt",
                pattern: "48 6B DE 70 4C 8B 7C 24 20 4D 8B 37 42 83 7C 33 04 00 0F 84 ?? ?? ?? ?? 4A 63 3C 33 85 FF 0F 88 ?? ?? ?? ?? 3B 3D ?? ?? ?? ?? 0F 8D ?? ?? ?? ?? 4C 8B 0D ?? ?? ?? ?? 48 83 3D ?? ?? ?? ?? 00 75 ?? 49 8B D1 B9 99 C4 3E 48 48 8B 05 ?? ?? ?? ?? FF D0 48 8B D0",
                extraction: TargetExtraction::RipRelative32 {
                    displacement_offset: 0x4C,
                    instruction_end_offset: 0x50,
                },
            },
            keyed_data_rva: 0x10CF_CF28,
            secondary_keyed_data_rva: 0x10CF_CF20,
            shellcode_size: 512,
        },
        gnames: GNamesDefinition {
            locator: LocatorDefinition {
                name: "GNames",
                pattern: "E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 0F 85 ?? ?? ?? ?? 48 8B D1 B9 5E C4 3E 48 48 8B 05 ?? ?? ?? ?? FF D0 4C 8B F8",
                extraction: TargetExtraction::RelativeCallThenRipRelative32 {
                    call_displacement_offset: 1,
                    call_instruction_end_offset: 5,
                    target_displacement_offset: 0x514,
                    target_instruction_end_offset: 0x518,
                },
            },
            chunk_size: 0x3F30,
            chunks_offset: 0x10,
            element_count_offset: 0x08,
            chunk_count_offset: 0,
            count_width: 8,
            counts_encrypted: false,
            chunks_xe_key: Some(GNamesXeKey {
                key: 0x483E_C41B,
                secondary: false,
            }),
            element_count_xe_key: Some(GNamesXeKey {
                key: 0x483E_C5F1,
                secondary: false,
            }),
            chunk_count_xe_key: Some(GNamesXeKey {
                key: 0x483E_C4AC,
                secondary: false,
            }),
            entry_header_xe_key: Some(GNamesXeKey {
                key: 0x483E_C44D,
                secondary: false,
            }),
            root_pointer_dereferences: 0,
            root_xe_steps: vec![GNamesXeStep {
                key: 0x483E_C435,
                secondary: false,
                dereference_after: false,
            }],
            root_steps: vec![],
            entry_xe_keys: vec![],
        },
        gobjects: GObjectsDefinition {
            locator: LocatorDefinition {
                name: "GObjects",
                pattern: gobjects_prefix,
                extraction: TargetExtraction::RipRelative32 {
                    displacement_offset: 0x33,
                    instruction_end_offset: 0x37,
                },
            },
            count_delta: -0x10,
            array_xe_key: 0x483E_C499,
            array_xe_secondary: false,
        },
        item_layout: GObjectsItemLayout::raw(0x18, 0),
        layout: verified_tsl_uobject_layout(),
    }
}

/// Ghidra-validated UObject and reflection layout for the current target
/// module identity. Runtime callers must still validate it against the
/// attached GObjects and retained GNames cache before consuming it.
pub(crate) fn verified_tsl_uobject_layout() -> Ue4Layout {
    Ue4Layout {
        gnames_chunks: 0,
        uobject_size: 0x40,
        uobject_internal_index: 0x18,
        uobject_class: 0x08,
        // Runtime consumer semantics: OBJECT_ID at +0x14 is the primary
        // GNames word and OBJECT_ID_2 at +0x10 is an independent fallback.
        uobject_name_index: 0x14,
        uobject_name_number: 0x10,
        uobject_outer: 0x20,
        uobject_decrypt: verified_tsl_uobject_transforms(),
        ufield_next: 0x30,
        ustruct_children: 0x38,
        ustruct_child_properties: 0xB0,
        ustruct_properties_size: 0x90,
        ustruct_min_alignment: 0xA8,
        ustruct_super: 0xD0,
        uproperty_array_dim: 0x78,
        uproperty_element_size: 0x68,
        uproperty_flags: 0x48,
        uproperty_offset: 0x60,
        uproperty_offset_encoding: PropertyOffsetEncoding::AddressSelectedMixV1,
        uproperty_type_data: 0x88,
        uproperty_type_data_2: 0x90,
        bool_byte_offset: 0x89,
        bool_byte_mask: 0x8A,
        bool_field_mask: 0x8B,
        uenum_names: 0x48,
        uenum_name_index: 4,
        ufunction_flags: 0x124,
    }
}

fn verified_tsl_uobject_transforms() -> UObjectTransforms {
    // Verified against TslGame_dump.exe (PE timestamp 0x6A57791B, image size
    // 0x1A61E000) at RVA 0x002FA238. The two candidate name indices at +0x10
    // (OBJECT_ID_2) and +0x14 (OBJECT_ID) are encrypted independently.
    UObjectTransforms {
        internal_index: Some(BitMix32 {
            xor_key: 0x9E74_1ADF,
            rotate_right: 19,
            shift_left: 29,
            left_mask: u32::MAX,
            shift_right: 3,
            right_mask: 0x1FFF_0000,
            final_xor: 0x03F1_0838,
        }),
        class: Some(BitMix64 {
            xor_key: 0x9747_879C_F147_8EB5,
            rotate_right: 13,
            shift_left: 19,
            left_mask: 0xFFFF_FFFF_0000_0000,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0xA174_3382_10E0_1547,
        }),
        name_low: Some(BitMix32 {
            // Equivalent to the supplied current-build OBJECT_ID_2 recipe:
            // ((raw & 0xFFFF_FC00) << 6)
            //   ^ (raw ^ 0xF4A0_8D00).rotate_right(10)
            //   ^ 0xE670_EFDC.
            // BitMix32 applies the left shift after xor_key, so the shifted
            // key contribution is folded into final_xor.
            xor_key: 0xF4A0_8D00,
            rotate_right: 10,
            shift_left: 6,
            left_mask: 0xFFFF_0000,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0xCE53_EFDC,
        }),
        name_high: Some(BitMix32 {
            xor_key: 0x2CC4_983F,
            rotate_right: 22,
            shift_left: 26,
            left_mask: u32::MAX,
            shift_right: 6,
            right_mask: 0x03FF_0000,
            final_xor: 0x90AD_748F,
        }),
        name_index_high: true,
        name_secondary_index: true,
        outer: Some(BitMix64 {
            xor_key: 0x006A_2DA3_C1BE_63D4,
            rotate_right: 39,
            shift_left: 57,
            left_mask: u64::MAX,
            shift_right: 7,
            right_mask: 0x01FF_FFFF_0000_0000,
            final_xor: 0xDD31_71A5_54AC_A2C7,
        }),
        ..UObjectTransforms::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_fuobject_item_reads_live_pointer_at_offset_zero() {
        let item = current_engine().item_layout;
        let live_item = [
            0x00, 0x00, 0xA3, 0x92, 0x49, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
        ];
        let offset = item.object_pointer_offset as usize;
        let pointer = u64::from_le_bytes(live_item[offset..offset + 8].try_into().unwrap());

        assert_eq!(item.stride, 0x18);
        assert_eq!(offset, 0);
        assert_eq!(pointer, 0x0000_0249_92A3_0000);
    }

    #[test]
    fn current_uobject_fname_uses_high_word_for_name_index() {
        let transforms = current_engine().layout.uobject_decrypt;
        let low = transforms.name_low.expect("current FName low transform");
        let high = transforms.name_high.expect("current FName high transform");

        // The two encrypted words are semantically paired as number at +0x10
        // and GNames ID at +0x14. The index sample remains independently
        // evidenced as `/Script/CoreUObject` (GNames ID 1324).
        let _decoded_number = low.decrypt(0x1DC9_B989);
        assert_eq!(high.decrypt(0x443C_DBA3), 1324);
        assert!(transforms.name_index_high);
    }

    #[test]
    fn current_reflection_layout_matches_live_ue427_records() {
        let layout = current_engine().layout;

        assert_eq!(layout.ufield_next, 0x30);
        assert_eq!(layout.uobject_name_index, 0x14);
        assert_eq!(layout.uobject_name_number, 0x10);
        assert_eq!(layout.ustruct_children, 0x38);
        assert_eq!(layout.ustruct_child_properties, 0xB0);
        assert_eq!(layout.ustruct_properties_size, 0x90);
        assert_eq!(layout.ustruct_min_alignment, 0xA8);
        assert_eq!(layout.ustruct_super, 0xD0);
        assert_eq!(layout.uproperty_array_dim, 0x78);
        assert_eq!(layout.uproperty_element_size, 0x68);
        assert_eq!(layout.uproperty_flags, 0x48);
        assert_eq!(layout.uproperty_offset, 0x60);
        assert_eq!(
            layout.uproperty_offset_encoding,
            PropertyOffsetEncoding::AddressSelectedMixV1
        );
        assert_eq!(layout.ufunction_flags, 0x124);
        assert_eq!(layout.uenum_names, 0x48);
        assert_eq!(layout.uenum_name_index, 4);
    }

    #[test]
    fn current_secondary_name_index_uses_updated_low_word_recipe() {
        let low = current_engine()
            .layout
            .uobject_decrypt
            .name_low
            .expect("current secondary name-index transform");

        for raw in [0x1DC9_B989u32, 0x1234_5678, 0xFFFF_FFFF] {
            let expected =
                ((raw & 0xFFFF_FC00) << 6) ^ (raw ^ 0xF4A0_8D00).rotate_right(10) ^ 0xE670_EFDC;
            assert_eq!(low.decrypt(raw), expected);
        }
    }
}
