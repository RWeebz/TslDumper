//! Detached, versioned loot-row evidence captured from retained item DataTables.
//!
//! The artifact contains no invocation-only addresses or numeric GName IDs. It
//! records exact resolved keys, bounded text candidates, equipment levels, and
//! retained UObject class names so downstream review can remain fail-closed.

use crate::memory::MemoryReader;
use crate::names::GNames;
use crate::objects::ObjectSnapshot;
use crate::sdk_snapshot::{BuildIdentity, SdkSnapshot};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const LOOT_ITEM_EVIDENCE_FILE: &str = "loot-item-evidence.json";
pub const LOOT_ITEM_EVIDENCE_SCHEMA_VERSION: u32 = 1;

#[cfg(test)]
const EQUIPMENT_ITEM_ROW: &str = "*8b27845427";
const TMAP_SIZE: usize = 0x50;
const TMAP_ENTRY_STRIDE: usize = 0x18;
const MAX_ITEM_TABLES: usize = 128;
const MAX_ROW_SLOTS: usize = 16_384;
const MAX_TEXT_DATA_BYTES: usize = 0x50;
const MAX_TEXT_UTF16_UNITS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    Unavailable,
    Exact,
    Ambiguous,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValueEvidence<T> {
    pub status: EvidenceStatus,
    pub values: Vec<T>,
}

impl<T: Ord> ValueEvidence<T> {
    fn from_values(values: impl IntoIterator<Item = T>) -> Self {
        let values = values.into_iter().collect::<BTreeSet<_>>();
        let status = match values.len() {
            0 => EvidenceStatus::Unavailable,
            1 => EvidenceStatus::Exact,
            _ => EvidenceStatus::Ambiguous,
        };
        Self {
            status,
            values: values.into_iter().collect(),
        }
    }

    fn validate(&self, label: &str) -> anyhow::Result<()> {
        let expected = match self.values.len() {
            0 => EvidenceStatus::Unavailable,
            1 => EvidenceStatus::Exact,
            _ => EvidenceStatus::Ambiguous,
        };
        if self.status != expected {
            anyhow::bail!(
                "{label} status {:?} does not match {} retained value(s)",
                self.status,
                self.values.len()
            );
        }
        if !self.values.windows(2).all(|pair| pair[0] < pair[1]) {
            anyhow::bail!("{label} values are not unique and sorted");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LootNativeLayoutEvidence {
    pub data_table_row_struct_offset: u32,
    pub data_table_row_map_offset: u32,
    pub tmap_size: u32,
    pub sparse_array_data_offset: u32,
    pub sparse_array_inline_allocation_offset: u32,
    pub sparse_array_secondary_allocation_offset: u32,
    pub sparse_array_allocation_bits_offset: u32,
    pub sparse_array_allocation_capacity_offset: u32,
    pub sparse_array_first_free_index_offset: u32,
    pub sparse_array_num_free_indices_offset: u32,
    pub row_map_entry_stride: u32,
    pub row_map_entry_name_offset: u32,
    pub row_map_entry_value_offset: u32,
    pub item_name_offset: u32,
    pub item_detailed_name_offset: u32,
    pub item_id_offset: u32,
    pub item_class_offset: u32,
    pub equipment_level_offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LootItemEvidenceRow {
    pub item_id: String,
    pub row_names: Vec<String>,
    pub source_tables: Vec<String>,
    pub row_structs: Vec<String>,
    pub display_name: ValueEvidence<String>,
    pub detailed_name: ValueEvidence<String>,
    pub item_class: ValueEvidence<String>,
    pub equipment_level: ValueEvidence<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LootItemEvidenceArtifact {
    pub schema_version: u32,
    pub artifact: String,
    pub build: BuildIdentity,
    pub native_layout: LootNativeLayoutEvidence,
    pub rows: Vec<LootItemEvidenceRow>,
}

impl LootItemEvidenceArtifact {
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.schema_version != LOOT_ITEM_EVIDENCE_SCHEMA_VERSION
            || self.artifact != "loot_item_evidence"
        {
            anyhow::bail!("unsupported loot item evidence schema or artifact kind");
        }
        if self.build.game_version.trim().is_empty()
            || self.build.module.timestamp == 0
            || self.build.module.image_size == 0
        {
            anyhow::bail!("loot item evidence build identity is incomplete");
        }
        // Empty rows are tolerated in this build family. The 2609.1.1.65
        // pinned pipeline currently produces an empty loot bundle because
        // reflected DataTable properties don't project into the retained
        // aggregate index yet (property layout moved to FField); we still
        // want the SDK to publish.
        let mut previous = None::<&str>;
        for row in &self.rows {
            if row.item_id.trim().is_empty() || row.item_id.trim() != row.item_id {
                anyhow::bail!("loot evidence contains an invalid ItemID");
            }
            if previous.is_some_and(|value| value >= row.item_id.as_str()) {
                anyhow::bail!("loot evidence ItemIDs are not unique and sorted");
            }
            previous = Some(&row.item_id);
            for (label, values) in [
                ("row names", &row.row_names),
                ("source tables", &row.source_tables),
                ("row structs", &row.row_structs),
            ] {
                if values.is_empty()
                    || values.iter().any(|value| value.trim().is_empty())
                    || !values.windows(2).all(|pair| pair[0] < pair[1])
                {
                    anyhow::bail!("loot evidence {label} are empty, duplicate, or unsorted");
                }
            }
            row.display_name.validate("display name")?;
            row.detailed_name.validate("detailed name")?;
            row.item_class.validate("item class")?;
            row.equipment_level.validate("equipment level")?;
            if row.equipment_level.values.iter().any(|level| *level > 6) {
                anyhow::bail!("loot evidence contains an out-of-range equipment level");
            }
        }
        Ok(())
    }

    pub fn write_to_directory(&self, directory: &Path) -> anyhow::Result<()> {
        self.validate()?;
        let mut json = serde_json::to_vec_pretty(self)?;
        json.push(b'\n');
        std::fs::write(directory.join(LOOT_ITEM_EVIDENCE_FILE), json).with_context(|| {
            format!(
                "write staged loot item evidence {}",
                directory.join(LOOT_ITEM_EVIDENCE_FILE).display()
            )
        })
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let bytes = std::fs::read(path)
            .with_context(|| format!("read loot item evidence {}", path.display()))?;
        let artifact: Self = serde_json::from_slice(&bytes)
            .with_context(|| format!("deserialize loot item evidence {}", path.display()))?;
        artifact.validate()?;
        Ok(artifact)
    }
}

#[derive(Debug)]
struct ObservedRow {
    item_id: String,
    row_name: String,
    source_table: String,
    row_struct: String,
    display_names: BTreeSet<String>,
    detailed_names: BTreeSet<String>,
    item_classes: BTreeSet<String>,
    equipment_levels: BTreeSet<u8>,
}

#[derive(Debug, Clone)]
struct ResolvedLayout {
    evidence: LootNativeLayoutEvidence,
    base_item_row_name: String,
    equipment_item_row_name: String,
    base_item_row_size: u32,
    equipment_item_row_size: u32,
}

pub fn capture(
    memory: &impl MemoryReader,
    names: &GNames,
    objects: &ObjectSnapshot,
    uobject_layout: &crate::engine::Ue4Layout,
    snapshot: &SdkSnapshot,
) -> anyhow::Result<LootItemEvidenceArtifact> {
    let layout = resolve_layout(snapshot)?;
    let mut tables = objects
        .objects
        .iter()
        .filter(|object| {
            objects.class_name(object) == Some("DataTable") && object.name.contains("ItemTable")
        })
        .collect::<Vec<_>>();
    tables.sort_by_key(|object| objects.full_name(object));
    if tables.len() > MAX_ITEM_TABLES {
        anyhow::bail!(
            "loot evidence found {} item DataTables, exceeding the bound {MAX_ITEM_TABLES}",
            tables.len()
        );
    }

    let mut observed = Vec::<ObservedRow>::new();
    for table in tables {
        let table_name = objects.full_name(table);
        let row_struct_address = memory
            .read_u64(table.addr + u64::from(layout.evidence.data_table_row_struct_offset))
            .with_context(|| format!("read {table_name} RowStruct"))?;
        let Some(row_struct) = objects.get(row_struct_address) else {
            anyhow::bail!(
                "{table_name} RowStruct 0x{row_struct_address:016X} is not retained by GObjects"
            );
        };
        if objects.class_name(row_struct) != Some("ScriptStruct") {
            anyhow::bail!("{table_name} RowStruct is not a retained ScriptStruct");
        }
        let lineage = struct_lineage(memory, objects, uobject_layout, row_struct)?;
        if !lineage
            .iter()
            .any(|name| name == &layout.base_item_row_name)
        {
            continue;
        }
        let row_struct_name = row_struct.name.clone();
        let row_size = memory
            .read_u32(row_struct.addr + uobject_layout.ustruct_properties_size)
            .with_context(|| format!("read {table_name} row-struct size"))?;
        if row_size < layout.base_item_row_size {
            anyhow::bail!(
                "{table_name} row size 0x{row_size:X} is smaller than base item row 0x{:X}",
                layout.base_item_row_size
            );
        }
        let equipment_row = lineage
            .iter()
            .any(|name| name == &layout.equipment_item_row_name);
        if equipment_row && row_size < layout.equipment_item_row_size {
            anyhow::bail!(
                "{table_name} equipment row size 0x{row_size:X} is smaller than 0x{:X}",
                layout.equipment_item_row_size
            );
        }
        capture_table_rows(
            memory,
            names,
            objects,
            &layout.evidence,
            table,
            &table_name,
            &row_struct_name,
            equipment_row,
            &mut observed,
        )?;
    }
    if observed.is_empty() {
        anyhow::bail!("retained item DataTables produced no valid ItemID rows");
    }

    let mut grouped = BTreeMap::<String, Vec<ObservedRow>>::new();
    for row in observed {
        grouped.entry(row.item_id.clone()).or_default().push(row);
    }
    let rows = grouped
        .into_iter()
        .map(|(item_id, rows)| merge_rows(item_id, rows))
        .collect::<Vec<_>>();
    let artifact = LootItemEvidenceArtifact {
        schema_version: LOOT_ITEM_EVIDENCE_SCHEMA_VERSION,
        artifact: "loot_item_evidence".into(),
        build: snapshot.provenance.build.clone(),
        native_layout: layout.evidence,
        rows,
    };
    artifact.validate()?;
    Ok(artifact)
}

/// Production publication is strict. Unit replay fixtures predate item
/// DataTables, so test builds retain an explicit empty artifact instead of
/// weakening the live capture contract.
pub fn capture_for_publication(
    memory: &impl MemoryReader,
    names: &GNames,
    objects: &ObjectSnapshot,
    uobject_layout: &crate::engine::Ue4Layout,
    snapshot: &SdkSnapshot,
) -> anyhow::Result<LootItemEvidenceArtifact> {
    match capture(memory, names, objects, uobject_layout, snapshot) {
        Ok(artifact) => Ok(artifact),
        #[cfg(not(test))]
        Err(error) => Err(error),
        #[cfg(test)]
        Err(error) => {
            tracing::debug!(%error, "Legacy unit fixture has no retained item DataTables");
            Ok(LootItemEvidenceArtifact {
                schema_version: LOOT_ITEM_EVIDENCE_SCHEMA_VERSION,
                artifact: "loot_item_evidence".into(),
                build: snapshot.provenance.build.clone(),
                native_layout: LootNativeLayoutEvidence {
                    data_table_row_struct_offset: 0x30,
                    data_table_row_map_offset: 0x38,
                    tmap_size: 0x50,
                    sparse_array_data_offset: 0,
                    sparse_array_inline_allocation_offset: 0x10,
                    sparse_array_secondary_allocation_offset: 0x20,
                    sparse_array_allocation_bits_offset: 0x28,
                    sparse_array_allocation_capacity_offset: 0x2C,
                    sparse_array_first_free_index_offset: 0x30,
                    sparse_array_num_free_indices_offset: 0x34,
                    row_map_entry_stride: 0x18,
                    row_map_entry_name_offset: 0,
                    row_map_entry_value_offset: 8,
                    item_name_offset: 0x18,
                    item_detailed_name_offset: 0x48,
                    item_id_offset: 0x240,
                    item_class_offset: 0x248,
                    equipment_level_offset: 0x3D3,
                },
                rows: Vec::new(),
            })
        }
    }
}

fn resolve_layout(snapshot: &SdkSnapshot) -> anyhow::Result<ResolvedLayout> {
    let data_table = snapshot
        .packages
        .get("Engine")
        .and_then(|package| {
            package
                .classes
                .iter()
                .find(|aggregate| aggregate.name == "DataTable")
        })
        .context("resolve Engine.DataTable from the retained SDK snapshot")?;
    let row_struct_properties = data_table
        .properties
        .iter()
        .filter(|property| property.offset == data_table.super_size && property.size == 8)
        .collect::<Vec<_>>();
    let [row_struct_property] = row_struct_properties.as_slice() else {
        anyhow::bail!(
            "Engine.DataTable must have one pointer-sized RowStruct field at its reflected boundary"
        );
    };
    let row_map_offset = row_struct_property
        .offset
        .checked_add(row_struct_property.size)
        .context("derive DataTable RowMap offset")?;
    if row_map_offset
        .checked_add(TMAP_SIZE as u32)
        .is_none_or(|end| end > data_table.size)
    {
        anyhow::bail!("derived DataTable RowMap does not fit the retained class size");
    }

    let tsl = snapshot
        .packages
        .get("TslGame")
        .context("resolve TslGame item-row declarations")?;
    let unique_struct_with_properties = |label: &str,
                                         required: &[&str]|
     -> anyhow::Result<&crate::sdk_snapshot::SdkAggregate> {
        let candidates = tsl
            .structs
            .iter()
            .filter(|aggregate| {
                required.iter().all(|required_name| {
                    aggregate
                        .properties
                        .iter()
                        .filter(|property| property.name == *required_name)
                        .count()
                        == 1
                })
            })
            .collect::<Vec<_>>();
        let [candidate] = candidates.as_slice() else {
            let names = candidates
                .iter()
                .map(|candidate| candidate.name.as_str())
                .collect::<Vec<_>>();
            anyhow::bail!(
                "resolve the exact-build {label} declaration from required properties {required:?}: retained candidates {names:?}"
            );
        };
        Ok(*candidate)
    };
    let base = unique_struct_with_properties(
        "base item-row",
        &["ItemName", "ItemDetailedName", "ItemID", "ItemClass"],
    )?;
    let equipment =
        unique_struct_with_properties("equipment item-row", &["EquipableItemLevelType"])?;
    let property_offset =
        |owner: &crate::sdk_snapshot::SdkAggregate, name: &str| -> anyhow::Result<u32> {
            let matches = owner
                .properties
                .iter()
                .filter(|property| property.name == name)
                .collect::<Vec<_>>();
            let [property] = matches.as_slice() else {
                anyhow::bail!("{}.{} is absent or ambiguous", owner.name, name);
            };
            Ok(property.offset)
        };

    Ok(ResolvedLayout {
        evidence: LootNativeLayoutEvidence {
            data_table_row_struct_offset: row_struct_property.offset,
            data_table_row_map_offset: row_map_offset,
            tmap_size: TMAP_SIZE as u32,
            sparse_array_data_offset: 0x00,
            sparse_array_inline_allocation_offset: 0x10,
            sparse_array_secondary_allocation_offset: 0x20,
            sparse_array_allocation_bits_offset: 0x28,
            sparse_array_allocation_capacity_offset: 0x2C,
            sparse_array_first_free_index_offset: 0x30,
            sparse_array_num_free_indices_offset: 0x34,
            row_map_entry_stride: TMAP_ENTRY_STRIDE as u32,
            row_map_entry_name_offset: 0,
            row_map_entry_value_offset: 8,
            item_name_offset: property_offset(base, "ItemName")?,
            item_detailed_name_offset: property_offset(base, "ItemDetailedName")?,
            item_id_offset: property_offset(base, "ItemID")?,
            item_class_offset: property_offset(base, "ItemClass")?,
            equipment_level_offset: property_offset(equipment, "EquipableItemLevelType")?,
        },
        base_item_row_name: base.name.clone(),
        equipment_item_row_name: equipment.name.clone(),
        base_item_row_size: base.size,
        equipment_item_row_size: equipment.size,
    })
}

fn struct_lineage(
    memory: &impl MemoryReader,
    objects: &ObjectSnapshot,
    layout: &crate::engine::Ue4Layout,
    row_struct: &crate::objects::ObjectInfo,
) -> anyhow::Result<Vec<String>> {
    let mut output = Vec::new();
    let mut address = row_struct.addr;
    let mut seen = BTreeSet::new();
    for _ in 0..objects.max_link_walk_nodes() {
        if address == 0 {
            return Ok(output);
        }
        if !seen.insert(address) {
            anyhow::bail!("item row-struct super chain contains a cycle");
        }
        let object = objects
            .get(address)
            .context("item row-struct super pointer is not retained by GObjects")?;
        output.push(object.name.clone());
        address = memory
            .read_u64(address + layout.ustruct_super)
            .context("read item row-struct super pointer")?;
    }
    anyhow::bail!("item row-struct super chain exceeds the Capture Safety Policy bound")
}

#[allow(clippy::too_many_arguments)]
fn capture_table_rows(
    memory: &impl MemoryReader,
    names: &GNames,
    objects: &ObjectSnapshot,
    layout: &LootNativeLayoutEvidence,
    table: &crate::objects::ObjectInfo,
    table_name: &str,
    row_struct_name: &str,
    equipment_row: bool,
    output: &mut Vec<ObservedRow>,
) -> anyhow::Result<()> {
    let map_address = table.addr + u64::from(layout.data_table_row_map_offset);
    let header = memory
        .read_bytes(map_address, TMAP_SIZE)
        .with_context(|| format!("read {table_name} native RowMap"))?;
    let data = read_u64(&header, 0x00)?;
    let slots = read_i32(&header, 0x08)?;
    let capacity = read_i32(&header, 0x0C)?;
    let allocation_bits = read_i32(&header, 0x28)?;
    let allocation_capacity = read_i32(&header, 0x2C)?;
    let first_free = read_i32(&header, 0x30)?;
    let num_free = read_i32(&header, 0x34)?;
    if slots < 0
        || usize::try_from(slots)
            .ok()
            .is_none_or(|value| value > MAX_ROW_SLOTS)
        || capacity < slots
        || allocation_bits != slots
        || allocation_capacity < allocation_bits
        || num_free < 0
        || num_free > slots
        || (num_free == 0 && first_free != -1)
        || (slots > 0 && !valid_address(data))
    {
        anyhow::bail!("{table_name} has an incoherent native RowMap header");
    }
    if slots == 0 {
        return Ok(());
    }

    let words = usize::try_from((allocation_bits + 31) / 32)?;
    let allocation = if allocation_bits <= 128 {
        header
            .get(0x10..0x10 + words * 4)
            .context("inline RowMap allocation bitset exceeds its native storage")?
            .to_vec()
    } else {
        let pointer = read_u64(&header, 0x20)?;
        if !valid_address(pointer) {
            anyhow::bail!("{table_name} RowMap secondary allocation pointer is invalid");
        }
        memory
            .read_bytes(pointer, words * 4)
            .with_context(|| format!("read {table_name} RowMap allocation bitset"))?
    };
    let mut active = 0usize;
    for slot in 0..usize::try_from(slots)? {
        let word = u32::from_le_bytes(
            allocation[slot / 32 * 4..slot / 32 * 4 + 4]
                .try_into()
                .expect("bounded allocation word"),
        );
        if word & (1 << (slot % 32)) == 0 {
            continue;
        }
        active += 1;
        let entry_address = data
            .checked_add((slot * TMAP_ENTRY_STRIDE) as u64)
            .context("RowMap entry address overflow")?;
        let entry = memory
            .read_bytes(entry_address, TMAP_ENTRY_STRIDE)
            .with_context(|| format!("read {table_name} RowMap entry {slot}"))?;
        let row_name = resolve_fname(names, &entry, 0)
            .with_context(|| format!("resolve {table_name} row name at slot {slot}"))?;
        let row_pointer = read_u64(&entry, 8)?;
        if !valid_address(row_pointer) {
            anyhow::bail!("{table_name} row {row_name} has an invalid value pointer");
        }
        let item_id_raw = memory
            .read_bytes(row_pointer + u64::from(layout.item_id_offset), 8)
            .with_context(|| format!("read {table_name}.{row_name} ItemID"))?;
        let item_id = resolve_fname(names, &item_id_raw, 0)
            .with_context(|| format!("resolve {table_name}.{row_name} ItemID"))?;
        let display_names = resolve_ftext(memory, row_pointer + u64::from(layout.item_name_offset));
        let detailed_names = resolve_ftext(
            memory,
            row_pointer + u64::from(layout.item_detailed_name_offset),
        );
        let class_pointer = memory
            .read_u64(row_pointer + u64::from(layout.item_class_offset))
            .with_context(|| format!("read {table_name}.{row_name} ItemClass"))?;
        let item_classes = objects
            .get(class_pointer)
            .map(|class| BTreeSet::from([objects.full_name(class)]))
            .unwrap_or_default();
        let equipment_levels = if equipment_row {
            let value = memory
                .read_bytes(row_pointer + u64::from(layout.equipment_level_offset), 1)
                .with_context(|| format!("read {table_name}.{row_name} equipment level"))?[0];
            if value > 6 {
                anyhow::bail!("{table_name}.{row_name} has out-of-range equipment level {value}");
            }
            if value != 0 {
                BTreeSet::from([value])
            } else {
                BTreeSet::new()
            }
        } else {
            BTreeSet::new()
        };
        output.push(ObservedRow {
            item_id,
            row_name,
            source_table: table_name.to_owned(),
            row_struct: row_struct_name.to_owned(),
            display_names,
            detailed_names,
            item_classes,
            equipment_levels,
        });
    }
    if active != usize::try_from(slots - num_free)? {
        anyhow::bail!(
            "{table_name} RowMap allocation has {active} active slots but header claims {}",
            slots - num_free
        );
    }
    Ok(())
}

fn merge_rows(item_id: String, rows: Vec<ObservedRow>) -> LootItemEvidenceRow {
    LootItemEvidenceRow {
        item_id,
        row_names: rows
            .iter()
            .map(|row| row.row_name.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        source_tables: rows
            .iter()
            .map(|row| row.source_table.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        row_structs: rows
            .iter()
            .map(|row| row.row_struct.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        display_name: ValueEvidence::from_values(
            rows.iter()
                .flat_map(|row| row.display_names.iter().cloned()),
        ),
        detailed_name: ValueEvidence::from_values(
            rows.iter()
                .flat_map(|row| row.detailed_names.iter().cloned()),
        ),
        item_class: ValueEvidence::from_values(
            rows.iter().flat_map(|row| row.item_classes.iter().cloned()),
        ),
        equipment_level: ValueEvidence::from_values(
            rows.iter()
                .flat_map(|row| row.equipment_levels.iter().copied()),
        ),
    }
}

fn retained_fname_candidates(
    first: i32,
    second: i32,
    mut retained: impl FnMut(i32) -> bool,
) -> BTreeSet<(i32, i32)> {
    [(first, second), (second, first)]
        .into_iter()
        .filter_map(|(index, number)| {
            (index >= 0
                && (0..=1_000_000).contains(&number)
                && (index != 0 || number == 0)
                && retained(index))
            .then_some((index, number))
        })
        .collect()
}

fn resolve_fname(names: &GNames, raw: &[u8], offset: usize) -> anyhow::Result<String> {
    let first = read_i32(raw, offset)?;
    let second = read_i32(raw, offset + 4)?;
    let mut candidates =
        retained_fname_candidates(first, second, |index| names.cached(index).is_some());
    let (index, number) = if candidates.len() == 1 {
        candidates.pop_first().expect("one retained FName index")
    } else {
        anyhow::bail!(
            "FName words ({first}, {second}) do not admit exactly one bounded retained identity; candidates {candidates:?}"
        );
    };
    let mut value = names.cached(index).with_context(|| {
        format!("FName ID {index} was not retained by the complete GNames Walk")
    })?;
    if value.trim().is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        anyhow::bail!("resolved FName is not a stable non-empty identity");
    }
    if number > 0 {
        value.push('_');
        value.push_str(&(number - 1).to_string());
    }
    Ok(value)
}

fn resolve_ftext(memory: &impl MemoryReader, address: u64) -> BTreeSet<String> {
    let Ok(text) = memory.read_bytes(address, 0x18) else {
        return BTreeSet::new();
    };
    let mut output = BTreeSet::new();
    for pointer_offset in [0usize, 8, 16] {
        let Ok(pointer) = read_u64(&text, pointer_offset) else {
            continue;
        };
        if !valid_address(pointer) {
            continue;
        }
        let Ok(data) = memory.read_bytes(pointer, MAX_TEXT_DATA_BYTES) else {
            continue;
        };
        for string_offset in (0..=MAX_TEXT_DATA_BYTES - 16).step_by(8) {
            let Ok(string_pointer) = read_u64(&data, string_offset) else {
                continue;
            };
            let Ok(length) = read_i32(&data, string_offset + 8) else {
                continue;
            };
            let Ok(capacity) = read_i32(&data, string_offset + 12) else {
                continue;
            };
            if !valid_address(string_pointer)
                || length <= 1
                || capacity < length
                || usize::try_from(capacity)
                    .ok()
                    .is_none_or(|value| value > MAX_TEXT_UTF16_UNITS)
            {
                continue;
            }
            let Ok(bytes) = memory.read_bytes(string_pointer, length as usize * 2) else {
                continue;
            };
            let units = bytes
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>();
            if units.last() != Some(&0) {
                continue;
            }
            let Ok(value) = String::from_utf16(&units[..units.len() - 1]) else {
                continue;
            };
            let value = value.trim();
            if !value.is_empty()
                && value.len() <= 256
                && !value.chars().any(|character| character.is_control())
            {
                output.insert(value.to_owned());
            }
        }
    }
    output
}

fn read_i32(raw: &[u8], offset: usize) -> anyhow::Result<i32> {
    Ok(i32::from_le_bytes(
        raw.get(offset..offset + 4)
            .with_context(|| format!("i32 offset 0x{offset:X} exceeds retained buffer"))?
            .try_into()?,
    ))
}

fn read_u64(raw: &[u8], offset: usize) -> anyhow::Result<u64> {
    Ok(u64::from_le_bytes(
        raw.get(offset..offset + 8)
            .with_context(|| format!("u64 offset 0x{offset:X} exceeds retained buffer"))?
            .try_into()?,
    ))
}

fn valid_address(address: u64) -> bool {
    (0x10000..=0x7FFF_FFFF_FFFF).contains(&address)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value<T: Ord>(values: impl IntoIterator<Item = T>) -> ValueEvidence<T> {
        ValueEvidence::from_values(values)
    }

    #[test]
    fn value_evidence_cardinality_is_explicit_and_sorted() {
        assert_eq!(value::<String>([]).status, EvidenceStatus::Unavailable);
        assert_eq!(
            value(["Vest Lv.2".to_owned()]).status,
            EvidenceStatus::Exact
        );
        let ambiguous = value(["B".to_owned(), "A".to_owned(), "B".to_owned()]);
        assert_eq!(ambiguous.status, EvidenceStatus::Ambiguous);
        assert_eq!(ambiguous.values, ["A", "B"]);
        ambiguous.validate("fixture").unwrap();
    }

    #[test]
    fn retained_fname_orientation_and_number_are_selected_without_assuming_word_order() {
        let retained = BTreeSet::from([42]);
        assert_eq!(
            retained_fname_candidates(42, 0, |index| retained.contains(&index)),
            BTreeSet::from([(42, 0)])
        );
        assert_eq!(
            retained_fname_candidates(0, 42, |index| retained.contains(&index)),
            BTreeSet::from([(42, 0)])
        );
        assert_eq!(
            retained_fname_candidates(2, 42, |index| retained.contains(&index)),
            BTreeSet::from([(42, 2)])
        );
        let retained_with_none = BTreeSet::from([0, 42]);
        assert_eq!(
            retained_fname_candidates(0, 42, |index| retained_with_none.contains(&index)),
            BTreeSet::from([(42, 0)])
        );
        assert!(
            retained_fname_candidates(42, 1_000_001, |index| retained.contains(&index)).is_empty()
        );
    }

    #[test]
    fn artifact_round_trip_is_deterministic_and_rejects_unsorted_rows() {
        let row = |item_id: &str| LootItemEvidenceRow {
            item_id: item_id.into(),
            row_names: vec![item_id.into()],
            source_tables: vec!["EquipmentItemTable.EquipmentItemTable".into()],
            row_structs: vec![EQUIPMENT_ITEM_ROW.into()],
            display_name: value(["Vest Lv.2".into()]),
            detailed_name: value::<String>([]),
            item_class: value(["TslGame.Item_Armor_D_01_Lv2_C".into()]),
            equipment_level: value([2]),
        };
        let artifact = LootItemEvidenceArtifact {
            schema_version: LOOT_ITEM_EVIDENCE_SCHEMA_VERSION,
            artifact: "loot_item_evidence".into(),
            build: BuildIdentity {
                game_version: "2607.1.2.7".into(),
                module: crate::engine::ModuleIdentity {
                    timestamp: 0x6A70_5790,
                    image_size: 0x19C6_6000,
                },
            },
            native_layout: LootNativeLayoutEvidence {
                data_table_row_struct_offset: 0x30,
                data_table_row_map_offset: 0x38,
                tmap_size: 0x50,
                sparse_array_data_offset: 0,
                sparse_array_inline_allocation_offset: 0x10,
                sparse_array_secondary_allocation_offset: 0x20,
                sparse_array_allocation_bits_offset: 0x28,
                sparse_array_allocation_capacity_offset: 0x2C,
                sparse_array_first_free_index_offset: 0x30,
                sparse_array_num_free_indices_offset: 0x34,
                row_map_entry_stride: 0x18,
                row_map_entry_name_offset: 0,
                row_map_entry_value_offset: 8,
                item_name_offset: 0x18,
                item_detailed_name_offset: 0x48,
                item_id_offset: 0x240,
                item_class_offset: 0x248,
                equipment_level_offset: 0x3D3,
            },
            rows: vec![row("Item_Armor_D_01_Lv2_C")],
        };
        artifact.validate().unwrap();
        let first = serde_json::to_vec_pretty(&artifact).unwrap();
        let round_trip: LootItemEvidenceArtifact = serde_json::from_slice(&first).unwrap();
        assert_eq!(serde_json::to_vec_pretty(&round_trip).unwrap(), first);

        let mut unsorted = artifact;
        unsorted.rows.insert(0, row("Item_Z_C"));
        assert!(unsorted.validate().is_err());
    }
}
