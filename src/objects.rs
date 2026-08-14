use crate::decrypt::PointerDecrypt;
use crate::memory::MemoryReader;
use anyhow::Context;

pub struct GObjects {
    array: u64,
    count: i32,
    safety: crate::capture_profile::CaptureSafetyPolicy,
    complete_walks: std::sync::atomic::AtomicU8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectInfo {
    pub addr: u64,
    pub index: i32,
    pub class_ptr: u64,
    pub name: String,
    pub outer_ptr: u64,
    pub field_next: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DecodedFName {
    index: i32,
    number: i32,
    secondary_index: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectWalkStatus {
    VisitedEmpty,
    InvalidPointer,
    InvalidMapping,
    NonResident,
    PartialRead,
    MappingChanged,
    TransportFailed,
    ReadFailed,
    DecodeFailed,
    ItemDecodeFailed,
    SlotUnstable,
    Accepted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectWalkEntry {
    pub slot: i32,
    pub status: ObjectWalkStatus,
    pub object: Option<ObjectInfo>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ObjectSnapshot {
    pub objects: Vec<ObjectInfo>,
    pub entries: Vec<ObjectWalkEntry>,
    by_address: std::collections::HashMap<u64, usize>,
    max_link_walk_nodes: usize,
}

impl ObjectSnapshot {
    #[cfg(test)]
    pub fn from_objects(objects: Vec<ObjectInfo>) -> Self {
        let entries = objects
            .iter()
            .map(|object| ObjectWalkEntry {
                slot: object.index,
                status: ObjectWalkStatus::Accepted,
                object: Some(object.clone()),
                detail: None,
            })
            .collect();
        Self::from_entries(entries)
    }

    pub fn from_entries(entries: Vec<ObjectWalkEntry>) -> Self {
        Self::from_entries_with_policy(
            entries,
            crate::capture_profile::CaptureSafetyPolicy::current(),
        )
    }

    fn from_entries_with_policy(
        mut entries: Vec<ObjectWalkEntry>,
        safety: crate::capture_profile::CaptureSafetyPolicy,
    ) -> Self {
        entries.sort_by_key(|entry| entry.slot);
        let objects = entries
            .iter()
            .filter_map(|entry| entry.object.clone())
            .collect::<Vec<_>>();
        let by_address = objects
            .iter()
            .enumerate()
            .map(|(index, object)| (object.addr, index))
            .collect();
        Self {
            objects,
            entries,
            by_address,
            max_link_walk_nodes: safety.max_link_walk_nodes,
        }
    }

    pub fn get(&self, address: u64) -> Option<&ObjectInfo> {
        self.by_address
            .get(&address)
            .and_then(|index| self.objects.get(*index))
    }

    /// Revalidate one retained UObject identity without enumerating GObjects.
    ///
    /// Runtime Catalog Refresh uses this bounded check for the retained World
    /// cohort after a PID-pinned reattachment. It rereads only the already
    /// known object header and compares decoded identity fields; it neither
    /// discovers objects nor starts another registry walk.
    pub(crate) fn revalidate_object_identity(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        expected: &ObjectInfo,
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<()> {
        let raw = memory
            .read_bytes(expected.addr, layout.uobject_size)
            .with_context(|| {
                format!("reread retained UObject header at 0x{:016X}", expected.addr)
            })?;
        let raw_index = read_u32(&raw, layout.uobject_internal_index as usize)?;
        let observed_index = layout
            .uobject_decrypt
            .internal_index
            .map(|decoder| decoder.decrypt(raw_index))
            .unwrap_or(raw_index) as i32;
        let raw_class = read_u64(&raw, layout.uobject_class as usize)?;
        let observed_class = if let Some(decoder) = layout.uobject_decrypt.class {
            decoder.decrypt(raw_class)
        } else if let (Some(low), Some(high)) = (
            layout.uobject_decrypt.class_low,
            layout.uobject_decrypt.class_high,
        ) {
            let low = u64::from(low.decrypt(raw_class as u32));
            let high = u64::from(high.decrypt((raw_class >> 32) as u32));
            (high << 32) | low
        } else {
            decrypt.decrypt_ptr(raw_class)
        };
        let raw_outer = read_u64(&raw, layout.uobject_outer as usize)?;
        let observed_outer = layout
            .uobject_decrypt
            .outer
            .map(|decoder| decoder.decrypt(raw_outer))
            .unwrap_or_else(|| decrypt.decrypt_ptr(raw_outer));
        if observed_index != expected.index
            || observed_class != expected.class_ptr
            || observed_outer != expected.outer_ptr
        {
            anyhow::bail!(
                "retained UObject 0x{:016X} identity changed (index {} -> {}, class 0x{:016X} -> 0x{:016X}, outer 0x{:016X} -> 0x{:016X})",
                expected.addr,
                expected.index,
                observed_index,
                expected.class_ptr,
                observed_class,
                expected.outer_ptr,
                observed_outer
            );
        }
        Ok(())
    }

    pub(crate) fn max_link_walk_nodes(&self) -> usize {
        self.max_link_walk_nodes
    }

    pub fn class_name(&self, object: &ObjectInfo) -> Option<&str> {
        self.get(object.class_ptr).map(|class| class.name.as_str())
    }

    pub fn full_name(&self, object: &ObjectInfo) -> String {
        let mut names = vec![object.name.clone()];
        let mut outer = object.outer_ptr;
        for _ in 0..self.max_link_walk_nodes {
            let Some(info) = self.get(outer) else {
                break;
            };
            names.push(info.name.clone());
            if info.outer_ptr == outer {
                break;
            }
            outer = info.outer_ptr;
        }
        names.reverse();
        names.join(".")
    }

    pub fn package_name(&self, object: &ObjectInfo) -> String {
        let mut package = object.name.as_str();
        let mut outer = object.outer_ptr;
        for _ in 0..self.max_link_walk_nodes {
            let Some(info) = self.get(outer) else {
                break;
            };
            package = &info.name;
            if info.outer_ptr == 0 || info.outer_ptr == outer {
                break;
            }
            outer = info.outer_ptr;
        }
        package
            .strip_prefix("/Script/")
            .unwrap_or(package)
            .to_string()
    }
}

impl GObjects {
    #[cfg(test)]
    pub fn new(array: u64, count: i32) -> Self {
        Self::new_with_policy(
            array,
            count,
            crate::capture_profile::CaptureSafetyPolicy::current(),
        )
    }

    fn new_with_policy(
        array: u64,
        count: i32,
        safety: crate::capture_profile::CaptureSafetyPolicy,
    ) -> Self {
        Self {
            array,
            count,
            safety,
            complete_walks: std::sync::atomic::AtomicU8::new(0),
        }
    }

    pub(crate) fn complete_walk_count(&self) -> u8 {
        self.complete_walks
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Read a bounded cohort of candidate UObject addresses without committing
    /// to a UObject layout or starting the complete registry walk.
    pub(crate) fn sample_item_pointers(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        item: &crate::engine::GObjectsItemLayout,
        limit: usize,
    ) -> Vec<(i32, u64)> {
        if item.validate().is_err() {
            return Vec::new();
        }
        let count = usize::try_from(self.count.max(0)).unwrap_or(0).min(limit);
        (0..count)
            .filter_map(|slot| {
                let address = (slot as u64)
                    .checked_mul(item.stride)
                    .and_then(|offset| self.array.checked_add(offset))
                    .and_then(|address| address.checked_add(item.object_pointer_offset))?;
                let raw = memory.read_u64(address).ok()?;
                let pointer = item.object_pointer.decode(decrypt, raw);
                is_valid_heap_address(pointer).then_some((slot as i32, pointer))
            })
            .collect()
    }

    /// Require an object pointer to close through its claimed registry slot.
    /// This is a bounded bootstrap check and does not start a GObjects walk.
    pub(crate) fn slot_contains_pointer(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        item: &crate::engine::GObjectsItemLayout,
        slot: i32,
        pointer: u64,
    ) -> bool {
        if slot < 0 || slot >= self.count || item.validate().is_err() {
            return false;
        }
        u64::try_from(slot)
            .ok()
            .and_then(|slot| slot.checked_mul(item.stride))
            .and_then(|offset| self.array.checked_add(offset))
            .and_then(|address| address.checked_add(item.object_pointer_offset))
            .and_then(|address| memory.read_u64(address).ok())
            .map(|raw| item.object_pointer.decode(decrypt, raw))
            == Some(pointer)
    }

    /// Close an arbitrary UObject pointer through its decoded InternalIndex
    /// and the corresponding live GObjects slot. This is a bounded one-object
    /// membership proof; it does not retain the object or start a registry walk.
    pub(crate) fn object_pointer_slot(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        pointer: u64,
        item: &crate::engine::GObjectsItemLayout,
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<i32> {
        if !is_valid_heap_address(pointer) {
            anyhow::bail!("invalid UObject pointer 0x{pointer:016X}");
        }
        let index_address = pointer
            .checked_add(layout.uobject_internal_index)
            .context("UObject InternalIndex address overflow")?;
        let raw_index = memory
            .read_u32(index_address)
            .with_context(|| format!("read UObject InternalIndex at 0x{pointer:016X}"))?;
        let slot = self.decrypt_internal_index(raw_index, layout);
        if slot < 0 || slot >= self.count {
            anyhow::bail!(
                "UObject 0x{pointer:016X} decoded out-of-range GObjects slot {slot} (count {})",
                self.count
            );
        }
        let item_pointer_address = u64::try_from(slot)
            .ok()
            .and_then(|slot| slot.checked_mul(item.stride))
            .and_then(|offset| self.array.checked_add(offset))
            .and_then(|address| address.checked_add(item.object_pointer_offset))
            .context("GObjects item pointer address overflow")?;
        let observed_raw = memory
            .read_u64(item_pointer_address)
            .with_context(|| format!("read GObjects slot {slot} for UObject 0x{pointer:016X}"))?;
        let observed = item.object_pointer.decode(decrypt, observed_raw);
        if observed != pointer {
            anyhow::bail!(
                "UObject 0x{pointer:016X} decoded slot {slot}, but that slot contains 0x{observed:016X}"
            );
        }
        Ok(slot)
    }

    fn internal_index_offset(&self, layout: &crate::engine::Ue4Layout) -> usize {
        layout.uobject_internal_index as usize
    }

    fn decrypt_internal_index(&self, value: u32, layout: &crate::engine::Ue4Layout) -> i32 {
        layout
            .uobject_decrypt
            .internal_index
            .map(|decoder| decoder.decrypt(value))
            .unwrap_or(value) as i32
    }

    fn decrypt_class_pointer(
        &self,
        value: u64,
        decrypt: &impl PointerDecrypt,
        layout: &crate::engine::Ue4Layout,
    ) -> u64 {
        if let Some(decoder) = layout.uobject_decrypt.class {
            return decoder.decrypt(value);
        }

        match (
            layout.uobject_decrypt.class_low,
            layout.uobject_decrypt.class_high,
        ) {
            (Some(low), Some(high)) => {
                let low = low.decrypt(value as u32) as u64;
                let high = high.decrypt((value >> 32) as u32) as u64;
                (high << 32) | low
            }
            _ => decrypt.decrypt_ptr(value),
        }
    }

    #[cfg(test)]
    fn decode_fname_value(
        &self,
        value: u64,
        layout: &crate::engine::Ue4Layout,
    ) -> Option<DecodedFName> {
        if layout.uobject_decrypt.name_low.is_some() || layout.uobject_decrypt.name_high.is_some() {
            let low = layout
                .uobject_decrypt
                .name_low
                .map_or(value as u32, |decoder| decoder.decrypt(value as u32))
                as i32;
            let high = layout
                .uobject_decrypt
                .name_high
                .map_or((value >> 32) as u32, |decoder| {
                    decoder.decrypt((value >> 32) as u32)
                }) as i32;
            let (index, companion) = if layout.uobject_decrypt.name_index_high {
                (high, low)
            } else {
                (low, high)
            };
            return Some(DecodedFName {
                index,
                number: if layout.uobject_decrypt.name_secondary_index {
                    0
                } else {
                    companion
                },
                secondary_index: layout
                    .uobject_decrypt
                    .name_secondary_index
                    .then_some(companion),
            });
        }

        layout.uobject_decrypt.name.map(|decoder| {
            let decoded = decoder.decrypt(value);
            DecodedFName {
                index: decoded as u32 as i32,
                number: (decoded >> 32) as u32 as i32,
                secondary_index: None,
            }
        })
    }

    fn decode_fname(
        &self,
        raw: &[u8],
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<DecodedFName> {
        if layout.uobject_decrypt.name_low.is_some() || layout.uobject_decrypt.name_high.is_some() {
            let raw_index = read_u32(raw, layout.uobject_name_index as usize)?;
            let raw_companion = read_u32(raw, layout.uobject_name_number as usize)?;
            let index = if layout.uobject_decrypt.name_index_high {
                layout
                    .uobject_decrypt
                    .name_high
                    .map_or(raw_index, |decoder| decoder.decrypt(raw_index))
            } else {
                layout
                    .uobject_decrypt
                    .name_low
                    .map_or(raw_index, |decoder| decoder.decrypt(raw_index))
            } as i32;
            let companion = if layout.uobject_decrypt.name_index_high {
                layout
                    .uobject_decrypt
                    .name_low
                    .map_or(raw_companion, |decoder| decoder.decrypt(raw_companion))
            } else {
                layout
                    .uobject_decrypt
                    .name_high
                    .map_or(raw_companion, |decoder| decoder.decrypt(raw_companion))
            } as i32;
            return Ok(DecodedFName {
                index,
                number: if layout.uobject_decrypt.name_secondary_index {
                    0
                } else {
                    companion
                },
                secondary_index: layout
                    .uobject_decrypt
                    .name_secondary_index
                    .then_some(companion),
            });
        }

        if let Some(decoder) = layout.uobject_decrypt.name {
            let value = read_u64(raw, layout.uobject_name_index as usize)?;
            let decoded = decoder.decrypt(value);
            return Ok(DecodedFName {
                index: decoded as u32 as i32,
                number: (decoded >> 32) as u32 as i32,
                secondary_index: None,
            });
        }

        let index = read_u32(raw, layout.uobject_name_index as usize)? as i32;
        let number = read_u32(raw, layout.uobject_name_number as usize)? as i32;
        Ok(DecodedFName {
            index,
            number,
            secondary_index: None,
        })
    }

    fn decrypt_outer_pointer(
        &self,
        value: u64,
        decrypt: &impl PointerDecrypt,
        layout: &crate::engine::Ue4Layout,
    ) -> u64 {
        layout
            .uobject_decrypt
            .outer
            .map(|decoder| decoder.decrypt(value))
            .unwrap_or_else(|| decrypt.decrypt_ptr(value))
    }

    #[cfg(test)]
    pub fn initialize(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        count_rva: u32,
        array_rva: u32,
        _layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<Self> {
        Self::initialize_with_array_pointer(
            memory,
            decrypt,
            module_base,
            count_rva,
            array_rva,
            crate::engine::PointerDecoding::Xe {
                key: None,
                secondary: false,
            },
            crate::capture_profile::CaptureSafetyPolicy::current(),
        )
    }

    pub fn initialize_from_discovery(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        definition: &crate::bootstrap_discovery::DiscoveredGObjects,
    ) -> anyhow::Result<Self> {
        Self::initialize_from_discovery_with_policy(
            memory,
            decrypt,
            module_base,
            definition,
            crate::capture_profile::CaptureSafetyPolicy::current(),
        )
    }

    pub fn initialize_from_discovery_with_policy(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        definition: &crate::bootstrap_discovery::DiscoveredGObjects,
        safety: crate::capture_profile::CaptureSafetyPolicy,
    ) -> anyhow::Result<Self> {
        let array_rva = definition.array_storage_rva;
        let count_rva = i64::from(array_rva)
            .checked_add(i64::from(definition.count_delta))
            .and_then(|value| u32::try_from(value).ok())
            .context("derive GObjects count RVA from the resolved array root")?;
        Self::initialize_with_array_pointer(
            memory,
            decrypt,
            module_base,
            count_rva,
            array_rva,
            definition.array_pointer,
            safety,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn initialize_with_array_pointer(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        count_rva: u32,
        array_rva: u32,
        array_pointer: crate::engine::PointerDecoding,
        safety: crate::capture_profile::CaptureSafetyPolicy,
    ) -> anyhow::Result<Self> {
        let count = memory.read_i32(module_base + count_rva as u64)?;
        let count_u32 =
            u32::try_from(count).context("GObjects count is negative or exceeds u32")?;
        safety.validate_object_count(count_u32)?;
        let encrypted_array = memory.read_u64(module_base + array_rva as u64)?;
        let array = array_pointer.decode(decrypt, encrypted_array);
        if !is_valid_heap_address(array) {
            return Err(anyhow::anyhow!(
                "invalid GObjects array pointer: 0x{array:016X}"
            ));
        }
        Ok(Self::new_with_policy(array, count, safety))
    }

    #[cfg(test)]
    pub fn object_ptr(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        index: i32,
        item: &crate::engine::GObjectsItemLayout,
    ) -> anyhow::Result<u64> {
        if index < 0 || index >= self.count {
            return Err(anyhow::anyhow!("GObjects index out of range: {index}"));
        }
        let address = u64::try_from(index)
            .ok()
            .and_then(|index| index.checked_mul(item.stride))
            .and_then(|offset| self.array.checked_add(offset))
            .and_then(|address| address.checked_add(item.object_pointer_offset))
            .context("GObjects item pointer address overflow")?;
        let raw = memory.read_u64(address)?;
        Ok(item.object_pointer.decode(decrypt, raw))
    }

    #[cfg(test)]
    pub fn read_object(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        names: &crate::names::GNames,
        addr: u64,
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<ObjectInfo> {
        let raw = memory.read_bytes(addr, layout.uobject_size)?;
        self.parse_object_raw(memory, decrypt, names, addr, &raw, layout)
    }

    pub(crate) fn parse_object_raw(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        names: &crate::names::GNames,
        addr: u64,
        raw: &[u8],
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<ObjectInfo> {
        let enc_index = read_u32(raw, self.internal_index_offset(layout))?;
        let index = self.decrypt_internal_index(enc_index, layout);
        let raw_class_ptr = read_u64(raw, layout.uobject_class as usize)?;
        if raw_class_ptr == 0 {
            anyhow::bail!("object at 0x{addr:016X} has a null class pointer");
        }
        let class_ptr = self.decrypt_class_pointer(raw_class_ptr, decrypt, layout);
        let fname = self.decode_fname(raw, layout)?;
        let outer_ptr = self.decrypt_outer_pointer(
            read_u64(raw, layout.uobject_outer as usize)?,
            decrypt,
            layout,
        );
        let mut name = names
            .cached(fname.index)
            .or_else(|| fname.secondary_index.and_then(|index| names.cached(index)))
            .map(Ok)
            .unwrap_or_else(|| names.resolve(memory, decrypt, fname.index))?;
        if fname.number > 0 {
            name.push('_');
            name.push_str(&(fname.number - 1).to_string());
        }
        Ok(ObjectInfo {
            addr,
            index,
            class_ptr,
            name,
            outer_ptr,
            field_next: read_u64(raw, layout.ufield_next as usize).unwrap_or(0),
        })
    }

    pub(crate) fn parse_object_raw_cached(
        &self,
        decrypt: &impl PointerDecrypt,
        names: &crate::names::GNames,
        addr: u64,
        raw: &[u8],
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<ObjectInfo> {
        let enc_index = read_u32(raw, self.internal_index_offset(layout))?;
        let index = self.decrypt_internal_index(enc_index, layout);
        let raw_class_ptr = read_u64(raw, layout.uobject_class as usize)?;
        if raw_class_ptr == 0 {
            anyhow::bail!("object at 0x{addr:016X} has a null class pointer");
        }
        let class_ptr = self.decrypt_class_pointer(raw_class_ptr, decrypt, layout);
        let fname = self.decode_fname(raw, layout)?;
        let outer_ptr = self.decrypt_outer_pointer(
            read_u64(raw, layout.uobject_outer as usize)?,
            decrypt,
            layout,
        );
        let mut name = names
            .cached(fname.index)
            .or_else(|| fname.secondary_index.and_then(|index| names.cached(index)))
            .ok_or_else(|| {
            anyhow::anyhow!(
                "neither primary GNames ID {} nor secondary candidate {:?} was accepted by the captured complete name walk",
                fname.index,
                fname.secondary_index
            )
        })?;
        if fname.number > 0 {
            name.push('_');
            name.push_str(&(fname.number - 1).to_string());
        }
        Ok(ObjectInfo {
            addr,
            index,
            class_ptr,
            name,
            outer_ptr,
            field_next: read_u64(raw, layout.ufield_next as usize).unwrap_or(0),
        })
    }

    /// Take one batched snapshot of the full GObjects array and pre-cache every
    /// referenced GNames entry before constructing `ObjectInfo` values.
    #[cfg(test)]
    pub fn snapshot(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        names: &crate::names::GNames,
        item: &crate::engine::GObjectsItemLayout,
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<ObjectSnapshot> {
        self.snapshot_windowed(
            memory,
            decrypt,
            names,
            item,
            layout,
            crate::memory::DEFAULT_WALK_BATCH_SLOTS,
        )
    }

    pub fn snapshot_windowed(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        names: &crate::names::GNames,
        item: &crate::engine::GObjectsItemLayout,
        layout: &crate::engine::Ue4Layout,
        walk_batch_slots: usize,
    ) -> anyhow::Result<ObjectSnapshot> {
        use crate::memory::CapturedRanges;
        use rayon::prelude::*;

        self.safety.validate_walk_batch(walk_batch_slots)?;
        self.safety
            .validate_object_count(u32::try_from(self.count).context("invalid GObjects count")?)?;
        item.validate()
            .context("validate GObjects item layout before the complete walk")?;
        if self.complete_walk_count() != 0 {
            anyhow::bail!("GObjects has already been walked for this SDK Dump invocation");
        }
        let started_at = std::time::Instant::now();
        let count = self.count.max(0) as usize;
        let walk_span = tracing::info_span!(
            "gobjects_walk",
            total_slots = count,
            array = format_args!("0x{:016X}", self.array),
        );
        let _walk_guard = walk_span.enter();
        tracing::info!(walk_batch_slots, "Starting streamed GObjects Walk");
        let mut stage = crate::pipeline_debug::PipelineStage::measured(
            "sdk-snapshot",
            "complete-gobjects-walk",
            "gobjects_slots",
            count as u64,
        );
        let field_next_end = layout
            .ufield_next
            .checked_add(8)
            .and_then(|size| usize::try_from(size).ok())
            .context("UObject read bound overflow at UField::Next")?;
        let object_read_size = layout.uobject_size.max(field_next_end);
        if object_read_size > self.safety.max_uobject_read_bytes {
            anyhow::bail!(
                "UObject read size 0x{object_read_size:X} exceeds capture safety policy 0x{:X}",
                self.safety.max_uobject_read_bytes
            );
        }
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(count)
            .context("reserve terminal GObjects accounting records within policy")?;
        for start in (0..count).step_by(walk_batch_slots) {
            let end = count.min(start.saturating_add(walk_batch_slots));
            let mut slot_addresses = Vec::with_capacity(end - start);
            for slot in start..end {
                let Some(address) = (slot as u64)
                    .checked_mul(item.stride)
                    .and_then(|offset| offset.checked_add(item.object_pointer_offset))
                    .and_then(|offset| self.array.checked_add(offset))
                else {
                    let error = anyhow::anyhow!("GObjects item address overflow");
                    stage.fail(&error);
                    return Err(error);
                };
                slot_addresses.push((slot as i32, address));
            }
            let pointer_capture = CapturedRanges::capture(
                memory,
                &slot_addresses
                    .iter()
                    .map(|(_, address)| (*address, 8usize))
                    .collect::<Vec<_>>(),
            );
            let mut pending = Vec::<(i32, u64, u64)>::new();
            let mut window = std::collections::BTreeMap::<i32, ObjectWalkEntry>::new();
            for &(slot, address) in &slot_addresses {
                let raw = match pointer_capture.bytes(address, 8) {
                    Ok(raw) => raw,
                    Err(_) => {
                        window.insert(
                            slot,
                            object_read_failure(slot, &pointer_capture, address, 8),
                        );
                        continue;
                    }
                };
                let raw_pointer = read_u64(raw, 0).unwrap_or(0);
                let pointer = item.object_pointer.decode(decrypt, raw_pointer);
                if raw_pointer == 0 && pointer == 0 {
                    window.insert(
                        slot,
                        ObjectWalkEntry {
                            slot,
                            status: ObjectWalkStatus::VisitedEmpty,
                            object: None,
                            detail: None,
                        },
                    );
                } else if !is_valid_heap_address(pointer) {
                    let status =
                        if matches!(item.object_pointer, crate::engine::PointerDecoding::Raw) {
                            ObjectWalkStatus::InvalidPointer
                        } else {
                            ObjectWalkStatus::ItemDecodeFailed
                        };
                    window.insert(
                        slot,
                        object_walk_entry(
                            slot,
                            status,
                            format!(
                                "GObjects item pointer decoding produced non-canonical UObject pointer 0x{pointer:016X} from raw 0x{raw_pointer:016X}"
                            ),
                        ),
                    );
                } else {
                    pending.push((slot, pointer, address));
                }
            }

            let raw_capture = CapturedRanges::capture(
                memory,
                &pending
                    .iter()
                    .map(|(_, address, _)| (*address, object_read_size))
                    .collect::<Vec<_>>(),
            );
            let stability_capture = CapturedRanges::capture(
                memory,
                &pending
                    .iter()
                    .map(|(_, _, item_address)| (*item_address, 8usize))
                    .collect::<Vec<_>>(),
            );
            let mut captured = Vec::<(i32, u64, Vec<u8>)>::new();
            for (slot, address, item_address) in pending {
                let stable = stability_capture
                    .bytes(item_address, 8)
                    .ok()
                    .and_then(|raw| read_u64(raw, 0).ok())
                    .map(|raw| item.object_pointer.decode(decrypt, raw));
                if stable != Some(address) {
                    window.insert(
                        slot,
                        object_walk_entry(
                            slot,
                            ObjectWalkStatus::SlotUnstable,
                            format!(
                                "GObjects slot changed during capture: first 0x{address:016X}, second {}",
                                stable.map_or_else(|| "unreadable".into(), |value| format!("0x{value:016X}"))
                            ),
                        ),
                    );
                    continue;
                }
                match raw_capture.bytes(address, object_read_size) {
                    Ok(raw) => captured.push((slot, address, raw.to_vec())),
                    Err(_) => {
                        window.insert(
                            slot,
                            object_read_failure(slot, &raw_capture, address, object_read_size),
                        );
                    }
                }
            }

            let decoded = captured
                .par_iter()
                .map(|(slot, address, raw)| {
                    let result = self
                        .parse_object_raw_cached(decrypt, names, *address, raw, layout)
                        .and_then(|object| {
                            if object.index != *slot {
                                anyhow::bail!(
                                    "decoded UObject internal index {} does not match GObjects slot {}",
                                    object.index,
                                    slot
                                );
                            }
                            // Protected current builds can encode a terminal null
                            // Class pointer with a nonzero ciphertext. Bootstrap
                            // discovery already accepts that root shape; retain it
                            // here as well so objects that reference the root can be
                            // classified by its captured name. Every non-null Class
                            // value must still be a canonical heap pointer.
                            if object.class_ptr != 0 && !is_valid_heap_address(object.class_ptr) {
                                anyhow::bail!("decoded class pointer is non-canonical");
                            }
                            Ok(object)
                        });
                    (*slot, result)
                })
                .collect::<Vec<_>>();
            for (slot, result) in decoded {
                match result {
                    Ok(object) => {
                        window.insert(
                            slot,
                            ObjectWalkEntry {
                                slot,
                                status: ObjectWalkStatus::Accepted,
                                object: Some(object),
                                detail: None,
                            },
                        );
                    }
                    Err(error) => {
                        window.insert(
                            slot,
                            object_walk_entry(
                                slot,
                                ObjectWalkStatus::DecodeFailed,
                                format!("{error:#}"),
                            ),
                        );
                    }
                }
            }
            for slot in start..end {
                entries.push(window.remove(&(slot as i32)).unwrap_or_else(|| {
                    object_walk_entry(
                        slot as i32,
                        ObjectWalkStatus::DecodeFailed,
                        "GObjects Walk did not produce an accounting record",
                    )
                }));
            }
            stage.progress(end as u64);
        }
        let snapshot = ObjectSnapshot::from_entries_with_policy(entries, self.safety);
        tracing::info!(
            objects = snapshot.objects.len(),
            accounted_slots = snapshot.entries.len(),
            elapsed_ms = started_at.elapsed().as_millis() as u64,
            "GObjects Walk complete"
        );
        debug_assert_eq!(snapshot.entries.len(), count);
        self.complete_walks
            .store(1, std::sync::atomic::Ordering::Release);
        stage.complete();
        Ok(snapshot)
    }
}

fn object_read_failure(
    slot: i32,
    capture: &crate::memory::CapturedRanges,
    address: u64,
    size: usize,
) -> ObjectWalkEntry {
    use crate::memory::MemoryReadOutcome;

    let Some(read) = capture.get(address, size) else {
        return object_walk_entry(
            slot,
            ObjectWalkStatus::ReadFailed,
            format!("GObjects read at 0x{address:016X}+0x{size:X} was not captured"),
        );
    };
    let status = match read.result.outcome {
        MemoryReadOutcome::NonResident => ObjectWalkStatus::NonResident,
        MemoryReadOutcome::Invalid => ObjectWalkStatus::InvalidMapping,
        MemoryReadOutcome::Partial => ObjectWalkStatus::PartialRead,
        MemoryReadOutcome::MappingChanged => ObjectWalkStatus::MappingChanged,
        MemoryReadOutcome::TransportFailed => ObjectWalkStatus::TransportFailed,
        MemoryReadOutcome::Success
        | MemoryReadOutcome::PageTableReadFailed
        | MemoryReadOutcome::ProcessUnavailable
        | MemoryReadOutcome::Failed => ObjectWalkStatus::ReadFailed,
    };
    object_walk_entry(slot, status, read.result.diagnostic())
}

fn read_u32(raw: &[u8], offset: usize) -> anyhow::Result<u32> {
    Ok(u32::from_le_bytes(
        raw.get(offset..offset + 4)
            .ok_or_else(|| anyhow::anyhow!("u32 offset 0x{offset:X} outside object buffer"))?
            .try_into()?,
    ))
}

fn read_u64(raw: &[u8], offset: usize) -> anyhow::Result<u64> {
    Ok(u64::from_le_bytes(
        raw.get(offset..offset + 8)
            .ok_or_else(|| anyhow::anyhow!("u64 offset 0x{offset:X} outside object buffer"))?
            .try_into()?,
    ))
}

fn is_valid_heap_address(addr: u64) -> bool {
    (0x10000..=0x7FFFFFFFFFFF).contains(&addr)
}

fn object_walk_entry(
    slot: i32,
    status: ObjectWalkStatus,
    detail: impl Into<String>,
) -> ObjectWalkEntry {
    ObjectWalkEntry {
        slot,
        status,
        object: None,
        detail: Some(detail.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{FakeMemory, MemoryReader};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    #[test]
    fn bounded_item_probe_requires_a_complete_item_member() {
        let mut memory = FakeMemory::new();
        let array = 0x8000_0000;
        memory.write_u64(array, 0x9000_0000);
        memory.write_u64(array + 0x18, 0x9000_1000);
        let objects = GObjects::new(array, 2);
        let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);
        let invalid_item = crate::engine::GObjectsItemLayout::raw(0x18, 0x18);

        assert_eq!(
            objects.sample_item_pointers(&memory, &IdentityDecrypt, &item, 8),
            vec![(0, 0x9000_0000), (1, 0x9000_1000)]
        );
        assert!(
            objects
                .sample_item_pointers(&memory, &IdentityDecrypt, &invalid_item, 8)
                .is_empty()
        );
    }

    struct XorDecrypt;

    impl PointerDecrypt for XorDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value ^ 0x1111_1111
        }

        fn decrypt_ptr_with_key_slot(&self, key: u64, value: u64, secondary: bool) -> u64 {
            value ^ key ^ u64::from(secondary)
        }
    }

    #[test]
    fn gobjects_count_accepts_four_million_and_rejects_one_over_without_walking() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let array_rva = 0x2000;
        let array = 0x8000_0000;
        let definition = crate::bootstrap_discovery::DiscoveredGObjects {
            array_storage_rva: array_rva,
            count_delta: 8,
            array_pointer: crate::engine::PointerDecoding::Raw,
            pattern_raw_site_count: 1,
            pattern_decoded_candidate_count: 1,
        };
        let policy = crate::capture_profile::CaptureSafetyPolicy::current();
        memory.write_u64(module_base + u64::from(array_rva), array);
        memory.write_u32(module_base + u64::from(array_rva) + 8, 4_000_000);

        let accepted = GObjects::initialize_from_discovery_with_policy(
            &memory,
            &IdentityDecrypt,
            module_base,
            &definition,
            policy,
        )
        .expect("four-million-slot policy boundary");
        assert_eq!(accepted.count, 4_000_000);

        memory.write_u32(module_base + u64::from(array_rva) + 8, 4_000_001);
        let error = match GObjects::initialize_from_discovery_with_policy(
            &memory,
            &IdentityDecrypt,
            module_base,
            &definition,
            policy,
        ) {
            Ok(_) => panic!("one-over object count must fail before a walk"),
            Err(error) => error,
        };
        assert!(format!("{error:#}").contains("4000000"));
    }

    struct ChangingSlotMemory {
        inner: FakeMemory,
        slot_address: u64,
        first: u64,
        second: u64,
        slot_reads: AtomicUsize,
    }

    impl MemoryReader for ChangingSlotMemory {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            if address == self.slot_address && size == 8 {
                let read = self.slot_reads.fetch_add(1, Ordering::SeqCst);
                return Ok(if read == 0 { self.first } else { self.second }
                    .to_le_bytes()
                    .to_vec());
            }
            self.inner.read_bytes(address, size)
        }
    }

    #[test]
    fn changing_item_pointer_is_terminally_accounted_as_slot_unstable() {
        let mut inner = FakeMemory::new();
        let module_base = 0x1000_0000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block = 0x5000_2000;
        let entry = 0x5000_3000;
        let array = 0x6000_0000;
        let object = 0x7000_0000;
        inner.write_u64(module_base + 0x2000, root);
        inner.write_u64(root + 0x10, chunks);
        inner.write_u64(chunks, block);
        inner.write_u64(block, entry);
        let mut name = vec![0u8; 16 + 1_024];
        name[16..20].copy_from_slice(b"None");
        inner.write(entry, &name);
        let names = crate::names::GNames::initialize_with_metadata(
            &inner,
            &IdentityDecrypt,
            module_base,
            0x2000,
            4,
            &[],
            0x10,
            1,
            1,
        )
        .unwrap();
        names.walk(&inner, &IdentityDecrypt, 1).unwrap();
        inner.write(object, &[0u8; 0xB8]);
        let memory = ChangingSlotMemory {
            inner,
            slot_address: array,
            first: object,
            second: object + 0x1000,
            slot_reads: AtomicUsize::new(0),
        };

        let snapshot = GObjects::new(array, 1)
            .snapshot_windowed(
                &memory,
                &IdentityDecrypt,
                &names,
                &crate::engine::GObjectsItemLayout::raw(0x18, 0),
                &crate::engine::Ue4Layout::default(),
                1,
            )
            .unwrap();

        assert_eq!(snapshot.entries.len(), 1);
        assert_eq!(snapshot.entries[0].status, ObjectWalkStatus::SlotUnstable);
        assert!(snapshot.objects.is_empty());
    }

    #[test]
    fn item_pointer_decoding_is_independent_from_the_registry_root_recipe() {
        let mut memory = FakeMemory::new();
        let array = 0x8000_0000;
        let object = 0x9000_0000;
        memory.write_u64(array, object);
        let objects = GObjects::new(array, 1);
        let raw = crate::engine::GObjectsItemLayout::raw(0x18, 0);
        let incorrectly_xe = crate::engine::GObjectsItemLayout {
            object_pointer: crate::engine::PointerDecoding::Xe {
                key: Some(0x9000_0000),
                secondary: false,
            },
            ..raw
        };

        assert_eq!(
            objects.sample_item_pointers(&memory, &XorDecrypt, &raw, 8),
            vec![(0, object)]
        );
        assert!(
            objects
                .sample_item_pointers(&memory, &XorDecrypt, &incorrectly_xe, 8)
                .is_empty()
        );
    }

    #[test]
    fn arbitrary_link_membership_closes_beyond_the_fixed_sample_window() {
        let mut memory = FakeMemory::new();
        let array = 0x8000_0000;
        let pointer = 0x9000_0000;
        let slot = 6_017i32;
        let layout = crate::engine::Ue4Layout {
            uobject_internal_index: 0x20,
            ..Default::default()
        };
        memory.write_u64(array + slot as u64 * 0x18, pointer);
        memory.write_u32(pointer + 0x20, slot as u32);
        let objects = GObjects::new(array, 7_000);
        let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);

        assert_eq!(
            objects
                .object_pointer_slot(&memory, &IdentityDecrypt, pointer, &item, &layout)
                .unwrap(),
            slot
        );

        memory.write_u64(array + slot as u64 * 0x18, pointer + 0x1000);
        let error = objects
            .object_pointer_slot(&memory, &IdentityDecrypt, pointer, &item, &layout)
            .expect_err("slot mismatch must fail closed");
        assert!(format!("{error:#}").contains("that slot contains"));
    }

    struct NoBatchObjectArrayReads {
        inner: FakeMemory,
        array: u64,
        array_len: usize,
    }

    impl MemoryReader for NoBatchObjectArrayReads {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            self.inner.read_bytes(address, size)
        }

        fn read_batch(&self, requests: &[(u64, usize)]) -> anyhow::Result<Vec<Vec<u8>>> {
            let array_end = self.array + self.array_len as u64;
            if requests
                .iter()
                .any(|(address, _)| (self.array..array_end).contains(address))
            {
                anyhow::bail!("batch object-array reads are unavailable");
            }
            requests
                .iter()
                .map(|&(address, size)| self.read_bytes(address, size))
                .collect()
        }
    }

    struct CountingFailureMemory {
        inner: FakeMemory,
        fail_address: u64,
        failures: AtomicUsize,
    }

    impl MemoryReader for CountingFailureMemory {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            if address == self.fail_address {
                self.failures.fetch_add(1, Ordering::Relaxed);
                anyhow::bail!("simulated volatile UObject read failure");
            }
            self.inner.read_bytes(address, size)
        }
    }

    #[test]
    fn read_object_uses_layout_internal_index_without_cindex_export() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let gnames_rva = 0x2000;
        let gnames_global = 0x5000_1000;
        let chunks = 0x5000_2000;
        let block = 0x5000_3000;
        let entry = 0x5000_4000;
        let object = 0x6000_0000;
        let layout = crate::engine::Ue4Layout {
            uobject_internal_index: 0x18,
            ..Default::default()
        };

        memory.write_u64(module_base + gnames_rva, gnames_global);
        memory.write_u64(gnames_global + layout.gnames_chunks, chunks);
        memory.write_u64(chunks, block);
        memory.write_u64(block, entry);
        let mut entry_bytes = vec![0u8; 16 + 512];
        entry_bytes[16..21].copy_from_slice(b"Class");
        memory.write(entry, &entry_bytes);
        let names = crate::names::GNames::initialize_with_layout(
            &memory,
            &IdentityDecrypt,
            module_base,
            gnames_rva as u32,
            0x3F30,
            &[],
            &layout,
        )
        .expect("names initialize");

        let mut raw = vec![0u8; layout.uobject_size];
        raw[layout.uobject_class as usize..layout.uobject_class as usize + 8]
            .copy_from_slice(&0x7000_0000u64.to_le_bytes());
        raw[0x18..0x1C].copy_from_slice(&42u32.to_le_bytes());
        raw[layout.uobject_name_index as usize..layout.uobject_name_index as usize + 4]
            .copy_from_slice(&0u32.to_le_bytes());
        memory.write(object, &raw);

        let objects = GObjects::new(0x8000_0000, 1);

        let info = objects
            .read_object(&memory, &IdentityDecrypt, &names, object, &layout)
            .expect("object read");

        assert_eq!(info.index, 42);
    }

    #[test]
    fn package_name_canonicalizes_script_package_prefix() {
        let package = ObjectInfo {
            addr: 0x1000,
            index: 0,
            class_ptr: 0,
            name: "/Script/Engine".into(),
            outer_ptr: 0,
            field_next: 0,
        };
        let actor = ObjectInfo {
            addr: 0x2000,
            index: 1,
            class_ptr: 0,
            name: "Actor".into(),
            outer_ptr: package.addr,
            field_next: 0,
        };
        let snapshot = ObjectSnapshot::from_objects(vec![package, actor.clone()]);

        assert_eq!(snapshot.full_name(&actor), "/Script/Engine.Actor");
        assert_eq!(snapshot.package_name(&actor), "Engine");
    }

    #[test]
    fn current_build_fname_ciphers_keep_primary_and_secondary_index_pairing() {
        let layout = crate::engine::current_engine().layout;
        let objects = GObjects::new(0, 0);
        let raw_secondary = 0x1DC9_B989u32;
        let expected_secondary = (((raw_secondary & 0xFFFF_FC00) << 6)
            ^ (raw_secondary ^ 0xF4A0_8D00).rotate_right(10)
            ^ 0xE670_EFDC) as i32;

        for (cipher, expected_index) in [
            (0x443C_DBA3_1DC9_B989, 1324),
            (0x163D_89A2_1DC9_B989, 100),
            (0x3B7D_A4E2_1DC9_B989, 209),
            (0x447C_DBE3_1DC9_B989, 1325),
        ] {
            assert_eq!(
                objects.decode_fname_value(cipher, &layout),
                Some(DecodedFName {
                    index: expected_index,
                    number: 0,
                    secondary_index: Some(expected_secondary),
                })
            );
        }
    }

    #[test]
    fn read_object_decodes_transformed_fname_index_and_number() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let decrypted_global = 0x5000_2000;
        let chunks = 0x5000_3000;
        let block = 0x5000_4000;
        let entry = 0x5000_5000;
        let object = 0x6000_0000;
        let decrypted_name_id = 0x0AB9_542F;
        let name_xor_key = 0xA5A5_A5A5;
        let raw_name_id = decrypted_name_id ^ name_xor_key;
        let decrypted_number = 7u32;
        let number_xor_key = 0x5A5A_5A5A;
        let raw_number = decrypted_number ^ number_xor_key;
        let chunk_size = 0x3E4C;
        let (block_index, entry_index) =
            crate::names::decompose_index(decrypted_name_id as i32, chunk_size);

        memory.write_u64(module_base + global_rva as u64, decrypted_global);
        memory.write_u64(decrypted_global + 0x10, chunks);
        memory.write_u64(chunks + block_index as u64 * 8, block);
        memory.write_u64(block + entry_index as u64 * 8, entry);
        memory.write_u64(entry, 0);
        let mut name_bytes = [0u8; 256];
        name_bytes[..5].copy_from_slice(b"Class");
        memory.write(entry + 16, &name_bytes);
        let mut layout = crate::engine::Ue4Layout::default();
        layout.uobject_decrypt.name_low = Some(crate::engine::BitMix32 {
            xor_key: name_xor_key,
            rotate_right: 0,
            shift_left: 0,
            left_mask: 0,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0,
        });
        layout.uobject_decrypt.name_high = Some(crate::engine::BitMix32 {
            xor_key: number_xor_key,
            rotate_right: 0,
            shift_left: 0,
            left_mask: 0,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0,
        });
        let names = crate::names::GNames::initialize_with_layout(
            &memory,
            &IdentityDecrypt,
            module_base,
            global_rva,
            chunk_size,
            &[],
            &layout,
        )
        .expect("names initialize");

        let mut raw = vec![0u8; layout.uobject_size];
        let class_offset = layout.uobject_class as usize;
        let name_offset = layout.uobject_name_index as usize;
        let number_offset = layout.uobject_name_number as usize;
        raw[class_offset..class_offset + 8].copy_from_slice(&0x7000_0000u64.to_le_bytes());
        raw[name_offset..name_offset + 4].copy_from_slice(&raw_name_id.to_le_bytes());
        raw[number_offset..number_offset + 4].copy_from_slice(&raw_number.to_le_bytes());
        memory.write(object, &raw);
        let objects = GObjects::new(0x8000_0000, 1);

        let info = objects
            .read_object(&memory, &IdentityDecrypt, &names, object, &layout)
            .expect("object read");

        assert_eq!(info.name, "Class_6");
    }

    #[test]
    fn gobjects_reads_plain_object_pointer_by_index() {
        let mut memory = FakeMemory::new();
        let array = 0x5000_0000;
        let object = 0x6000_0000;
        let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);
        memory.write_u64(array + item.stride * 2, object);

        let objects = GObjects::new(array, 3);

        assert_eq!(
            objects
                .object_ptr(&memory, &IdentityDecrypt, 2, &item)
                .unwrap(),
            object
        );
    }

    #[test]
    fn initialize_does_not_require_an_external_cindex_recipe() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let count_rva = 0x2000;
        let array_rva = 0x3000;
        let array = 0x5000_0000;
        memory.write_u32(module_base + count_rva as u64, 3);
        memory.write_u64(module_base + array_rva as u64, array);

        let objects = GObjects::initialize(
            &memory,
            &IdentityDecrypt,
            module_base,
            count_rva,
            array_rva,
            &crate::engine::Ue4Layout::default(),
        )
        .expect("objects initialize");

        assert_eq!(objects.count, 3);
        assert_eq!(objects.array, array);
    }

    #[test]
    fn snapshot_walks_gobjects_using_the_retained_name_cache() {
        let mut memory = FakeMemory::new();
        let mut layout = crate::engine::Ue4Layout::default();
        let class_key = 0xA5A5_5A5A_DEAD_BEEFu64;
        layout.uobject_decrypt.class = Some(crate::engine::BitMix64 {
            xor_key: class_key,
            rotate_right: 0,
            shift_left: 0,
            left_mask: 0,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0,
        });
        let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);
        let module_base = 0x1000_0000;
        let gnames_rva = 0x2000;
        let gnames_global = 0x5000_1000;
        let chunks = 0x5000_2000;
        let block = 0x5000_3000;
        let class_entry = 0x5000_4000;
        let actor_entry = 0x5000_5000;
        let array = 0x6000_0000;
        let class_object: u64 = 0x7000_0000;
        let actor_object: u64 = 0x7000_1000;

        memory.write_u64(module_base + gnames_rva, gnames_global);
        memory.write_u64(gnames_global + layout.gnames_chunks, chunks);
        memory.write_u64(chunks, block);
        memory.write_u64(block + 8, class_entry);
        memory.write_u64(block + 16, actor_entry);
        for (entry, name) in [(class_entry, b"Class".as_slice()), (actor_entry, b"Actor")] {
            let mut entry_bytes = vec![0u8; 16 + 512];
            entry_bytes[16..16 + name.len()].copy_from_slice(name);
            memory.write(entry, &entry_bytes);
        }
        let names = crate::names::GNames::initialize_with_metadata(
            &memory,
            &IdentityDecrypt,
            module_base,
            gnames_rva as u32,
            0x4000,
            &[],
            layout.gnames_chunks,
            3,
            1,
        )
        .expect("names initialize");
        names.walk(&memory, &IdentityDecrypt, 8).unwrap();

        let mut items = vec![0u8; item.stride as usize * 3];
        for (slot, address) in [(0usize, class_object), (1, actor_object)] {
            let offset = slot * item.stride as usize + item.object_pointer_offset as usize;
            items[offset..offset + 8].copy_from_slice(&address.to_le_bytes());
        }
        memory.write(array, &items);

        let object_read_size = layout
            .uobject_size
            .max(layout.ufield_next.saturating_add(8) as usize);
        for (address, index, class_ptr, name_index) in [
            (class_object, 0u32, 0, 1u32),
            (actor_object, 1u32, class_object, 2u32),
        ] {
            let mut raw = vec![0u8; object_read_size];
            raw[layout.uobject_internal_index as usize..layout.uobject_internal_index as usize + 4]
                .copy_from_slice(&index.to_le_bytes());
            raw[layout.uobject_class as usize..layout.uobject_class as usize + 8]
                .copy_from_slice(&(class_ptr ^ class_key).to_le_bytes());
            raw[layout.uobject_name_index as usize..layout.uobject_name_index as usize + 4]
                .copy_from_slice(&name_index.to_le_bytes());
            memory.write(address, &raw);
        }

        let memory = NoBatchObjectArrayReads {
            inner: memory,
            array,
            array_len: items.len(),
        };

        let snapshot = GObjects::new(array, 3)
            .snapshot(&memory, &IdentityDecrypt, &names, &item, &layout)
            .expect("GObjects snapshot");

        assert_eq!(snapshot.objects.len(), 2);
        assert_eq!(snapshot.objects[0].name, "Class");
        assert_eq!(snapshot.objects[0].class_ptr, 0);
        assert_eq!(snapshot.objects[1].name, "Actor");
        assert_eq!(snapshot.class_name(&snapshot.objects[1]), Some("Class"));
        assert_eq!(names.cached(1).as_deref(), Some("Class"));
        assert_eq!(names.cached(2).as_deref(), Some("Actor"));
    }

    #[test]
    fn complete_gobjects_walk_accounts_for_every_slot_without_retrying() {
        let mut memory = FakeMemory::new();
        let layout = crate::engine::Ue4Layout::default();
        let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);
        let module_base = 0x1000_0000;
        let gnames_rva = 0x2000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block = 0x5000_2000;
        let name_entry = 0x5000_3000;
        memory.write_u64(module_base + gnames_rva, root);
        memory.write_u64(root + layout.gnames_chunks, chunks);
        memory.write_u64(chunks, block);
        memory.write_u64(block, name_entry);
        let mut name_raw = vec![0u8; 16 + 512];
        name_raw[16..20].copy_from_slice(b"None");
        memory.write(name_entry, &name_raw);
        let names = crate::names::GNames::initialize_with_metadata(
            &memory,
            &IdentityDecrypt,
            module_base,
            gnames_rva as u32,
            4,
            &[],
            layout.gnames_chunks,
            1,
            1,
        )
        .unwrap();
        names.walk(&memory, &IdentityDecrypt, 1).unwrap();

        let array = 0x6000_0000;
        let accepted = 0x7000_0000;
        let unreadable = 0x7000_1000;
        let undecodable = 0x7000_2000;
        for (slot, pointer) in [
            (0u64, 0),
            (1, u64::MAX),
            (2, accepted),
            (3, unreadable),
            (4, undecodable),
        ] {
            memory.write_u64(array + slot * item.stride, pointer);
        }
        let object_read_size = layout
            .uobject_size
            .max(layout.ufield_next.saturating_add(8) as usize);
        let mut accepted_raw = vec![0u8; object_read_size];
        accepted_raw
            [layout.uobject_internal_index as usize..layout.uobject_internal_index as usize + 4]
            .copy_from_slice(&2u32.to_le_bytes());
        accepted_raw[layout.uobject_class as usize..layout.uobject_class as usize + 8]
            .copy_from_slice(&accepted.to_le_bytes());
        memory.write(accepted, &accepted_raw);
        let undecodable_raw = vec![0u8; object_read_size];
        memory.write(undecodable, &undecodable_raw);
        let memory = CountingFailureMemory {
            inner: memory,
            fail_address: unreadable,
            failures: AtomicUsize::new(0),
        };

        let one_worker = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let four_workers = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();
        let objects = GObjects::new(array, 5);
        let snapshot = one_worker
            .install(|| {
                objects.snapshot_windowed(&memory, &IdentityDecrypt, &names, &item, &layout, 2)
            })
            .unwrap();
        assert_eq!(objects.complete_walk_count(), 1);
        let duplicate_error = objects
            .snapshot_windowed(&memory, &IdentityDecrypt, &names, &item, &layout, 2)
            .expect_err("one GObjects instance must deny a second complete walk");
        assert!(format!("{duplicate_error:#}").contains("already been walked"));
        let parallel_objects = GObjects::new(array, 5);
        let parallel_snapshot = four_workers
            .install(|| {
                parallel_objects.snapshot_windowed(
                    &memory,
                    &IdentityDecrypt,
                    &names,
                    &item,
                    &layout,
                    2,
                )
            })
            .unwrap();

        assert_eq!(snapshot.entries.len(), 5);
        assert_eq!(snapshot.entries[0].status, ObjectWalkStatus::VisitedEmpty);
        assert_eq!(snapshot.entries[1].status, ObjectWalkStatus::InvalidPointer);
        assert_eq!(snapshot.entries[2].status, ObjectWalkStatus::Accepted);
        assert_eq!(snapshot.entries[3].status, ObjectWalkStatus::ReadFailed);
        assert_eq!(snapshot.entries[4].status, ObjectWalkStatus::DecodeFailed);
        assert_eq!(snapshot.entries, parallel_snapshot.entries);
        assert_eq!(memory.failures.load(Ordering::Relaxed), 2);
    }
}
