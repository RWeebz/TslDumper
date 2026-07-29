//! Persistent presentation intent for the caller-selected Offset Catalog.
//!
//! Discovery modules provide typed items and provenance. This module only
//! validates explicit group membership and applies the reviewed output order.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const DECODER_GROUP: &str = "Name Decoders";
pub const CORE_GROUP: &str = "Core";
pub const UNASSIGNED_GROUP: &str = "Unassigned";
pub const DECRYPT_NAME_INDEX: &str = "DecryptNameIndex";
pub const DECRYPT_NAME_NUMBER: &str = "DecryptNameNumber";
pub const CORE_ITEMS: [&str; 8] = [
    "XENUINE_DECRYPT",
    "UWORLD",
    "GNAMES",
    "GNAMES_INNER_STORAGE",
    "CHUNK_SIZE",
    "GOBJECTS",
    "GOBJECTS_ARRAY_STORAGE",
    "GOBJECTS_COUNT_STORAGE",
];

pub fn is_locked_item(item: &str) -> bool {
    CORE_ITEMS.contains(&item)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectedOutputKind {
    Const,
    Function,
}

impl SelectedOutputKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Const => "const",
            Self::Function => "fn",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedOffsetItemSettings {
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_name: Option<String>,
}

impl Default for SelectedOffsetItemSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            output_name: None,
        }
    }
}

fn default_true() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedOffsetLayout {
    pub groups: Vec<SelectedOffsetGroup>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_settings: BTreeMap<String, SelectedOffsetItemSettings>,
}

impl Default for SelectedOffsetLayout {
    fn default() -> Self {
        Self {
            groups: vec![
                SelectedOffsetGroup {
                    name: CORE_GROUP.into(),
                    items: CORE_ITEMS.into_iter().map(str::to_owned).collect(),
                },
                SelectedOffsetGroup {
                    name: DECODER_GROUP.into(),
                    items: vec![DECRYPT_NAME_INDEX.into(), DECRYPT_NAME_NUMBER.into()],
                },
                SelectedOffsetGroup {
                    name: UNASSIGNED_GROUP.into(),
                    items: Vec::new(),
                },
            ],
            item_settings: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedOffsetGroup {
    pub name: String,
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedOffsetGroupProjection<T> {
    pub name: String,
    pub items: Vec<T>,
}

impl SelectedOffsetLayout {
    pub fn project(&self, allowed: &BTreeSet<String>) -> Self {
        let mut projected = self.clone();
        for group in &mut projected.groups {
            group.items.retain(|item| allowed.contains(item));
        }
        projected
            .item_settings
            .retain(|item, _| allowed.contains(item));
        projected
    }

    pub fn enabled_projection(&self, allowed: &BTreeSet<String>) -> Self {
        let enabled = allowed
            .iter()
            .filter(|item| self.is_enabled(item))
            .cloned()
            .collect();
        self.project(&enabled)
    }

    pub fn item_keys(&self) -> BTreeSet<String> {
        self.groups
            .iter()
            .flat_map(|group| group.items.iter().cloned())
            .collect()
    }

    pub fn output_kind(item: &str) -> SelectedOutputKind {
        if matches!(item, DECRYPT_NAME_INDEX | DECRYPT_NAME_NUMBER) {
            SelectedOutputKind::Function
        } else {
            SelectedOutputKind::Const
        }
    }

    pub fn output_name<'a>(&'a self, item: &'a str) -> &'a str {
        self.item_settings
            .get(item)
            .and_then(|settings| settings.output_name.as_deref())
            .unwrap_or(item)
    }

    pub fn is_enabled(&self, item: &str) -> bool {
        self.item_settings
            .get(item)
            .is_none_or(|settings| settings.enabled)
    }

    pub fn validate_output_name(item: &str, output_name: &str) -> anyhow::Result<()> {
        match Self::output_kind(item) {
            SelectedOutputKind::Const => validate_const_output_name(output_name),
            SelectedOutputKind::Function => validate_function_output_name(output_name),
        }?;
        if GENERATED_SUPPORT_VALUE_NAMES.contains(&output_name) {
            anyhow::bail!(
                "output name '{output_name}' is reserved by generated catalog support code"
            );
        }
        Ok(())
    }

    pub fn set_output_name(&mut self, item: &str, output_name: String) -> anyhow::Result<bool> {
        if is_locked_item(item) {
            anyhow::bail!("locked Core item '{item}' cannot be renamed");
        }
        if !self.item_keys().contains(item) {
            anyhow::bail!("Selected Offset Layout does not contain item '{item}'");
        }
        Self::validate_output_name(item, &output_name)?;
        if self.output_name(item) == output_name {
            return Ok(false);
        }

        let mut candidate = self.clone();
        let settings = candidate.item_settings.entry(item.to_owned()).or_default();
        settings.output_name = (output_name != item).then_some(output_name);
        candidate.prune_default_settings();
        candidate.validate_structure()?;
        *self = candidate;
        Ok(true)
    }

    pub fn set_enabled(
        &mut self,
        item: &str,
        enabled: bool,
        required: &BTreeSet<String>,
    ) -> anyhow::Result<bool> {
        if !self.item_keys().contains(item) {
            anyhow::bail!("Selected Offset Layout does not contain item '{item}'");
        }
        if !enabled && required.contains(item) {
            anyhow::bail!("required publication item '{item}' cannot be disabled");
        }
        if self.is_enabled(item) == enabled {
            return Ok(false);
        }

        let mut candidate = self.clone();
        candidate
            .item_settings
            .entry(item.to_owned())
            .or_default()
            .enabled = enabled;
        candidate.prune_default_settings();
        candidate.validate_structure()?;
        *self = candidate;
        Ok(true)
    }

    pub fn validate_required_enabled(&self, required: &BTreeSet<String>) -> anyhow::Result<()> {
        let disabled = required
            .iter()
            .filter(|item| !self.is_enabled(item))
            .cloned()
            .collect::<Vec<_>>();
        if !disabled.is_empty() {
            anyhow::bail!(
                "required publication items cannot be disabled: {}",
                disabled.join(", ")
            );
        }
        Ok(())
    }

    fn validate_structure_for_save(&self) -> anyhow::Result<()> {
        if self.groups.is_empty() {
            anyhow::bail!("Selected Offset Layout must contain at least one group");
        }
        let mut group_names = BTreeSet::new();
        for group in &self.groups {
            validate_group_name(&group.name)?;
            let folded = group.name.to_ascii_lowercase();
            if !group_names.insert(folded) {
                anyhow::bail!(
                    "Selected Offset Layout group '{}' is duplicated",
                    group.name
                );
            }
            for item in &group.items {
                if item.trim().is_empty() {
                    anyhow::bail!("Selected Offset Layout contains an empty item key");
                }
            }
        }
        if self
            .groups
            .last()
            .is_none_or(|group| group.name != UNASSIGNED_GROUP)
        {
            anyhow::bail!("Selected Offset Layout must keep the reserved Unassigned group last");
        }
        let assigned = self.item_keys();
        for (item, settings) in &self.item_settings {
            if !assigned.contains(item) {
                anyhow::bail!("Selected Offset Layout settings reference unknown item '{item}'");
            }
            if is_locked_item(item)
                && (!settings.enabled
                    || settings
                        .output_name
                        .as_deref()
                        .is_some_and(|name| name != item))
            {
                anyhow::bail!("locked Core item '{item}' cannot change publication settings");
            }
            if let Some(output_name) = &settings.output_name {
                Self::validate_output_name(item, output_name)?;
            }
        }
        let mut output_names = BTreeMap::<&str, &str>::new();
        for item in &assigned {
            let output_name = self.output_name(item);
            if let Some(previous) = output_names.insert(output_name, item) {
                anyhow::bail!(
                    "Selected Offset Layout output name '{output_name}' is shared by '{previous}' and '{item}'"
                );
            }
        }
        Ok(())
    }

    pub fn validate_structure(&self) -> anyhow::Result<()> {
        self.validate_structure_for_save()?;
        let mut item_names = BTreeSet::new();
        for item in self.groups.iter().flat_map(|group| &group.items) {
            if !item_names.insert(item.as_str()) {
                anyhow::bail!("Selected Offset Layout item '{item}' is assigned more than once");
            }
        }
        Ok(())
    }

    pub fn validate_plan(&self, planned: &BTreeSet<String>) -> anyhow::Result<()> {
        self.validate_structure()?;
        let assigned = self
            .groups
            .iter()
            .flat_map(|group| group.items.iter().cloned())
            .collect::<BTreeSet<_>>();
        let missing = planned.difference(&assigned).cloned().collect::<Vec<_>>();
        let orphaned = assigned.difference(planned).cloned().collect::<Vec<_>>();
        if !missing.is_empty() {
            anyhow::bail!(
                "Selected Offset Layout has unassigned planned items: {}",
                missing.join(", ")
            );
        }
        if !orphaned.is_empty() {
            anyhow::bail!(
                "Selected Offset Layout has unknown or orphaned items: {}",
                orphaned.join(", ")
            );
        }
        let unassigned = self
            .groups
            .iter()
            .find(|group| group.name == UNASSIGNED_GROUP)
            .expect("structure validation requires the reserved group");
        if !unassigned.items.is_empty() {
            anyhow::bail!(
                "Selected Offset Layout review is incomplete; move these items out of Unassigned: {}",
                unassigned.items.join(", ")
            );
        }
        Ok(())
    }

    pub fn validate_plan_for_save(&self, _planned: &BTreeSet<String>) -> anyhow::Result<()> {
        self.validate_structure_for_save()
    }

    pub fn reconcile(&mut self, planned: &BTreeSet<String>) {
        let existing = self
            .groups
            .iter()
            .flat_map(|group| group.items.iter().cloned())
            .collect::<BTreeSet<_>>();
        for group in &mut self.groups {
            group.items.retain(|item| planned.contains(item));
        }
        self.item_settings.retain(|item, _| planned.contains(item));
        let missing = planned.difference(&existing).cloned().collect::<Vec<_>>();
        let unassigned = self.ensure_unassigned_group();
        unassigned.items.extend(missing);
        unassigned.items.sort();
        unassigned.items.dedup();
    }

    /// Insert the mandatory identities directly into Core. Locking follows
    /// item identity after this migration, so later group moves are allowed.
    pub fn insert_locked_core_items(&mut self) {
        for group in &mut self.groups {
            group.items.retain(|item| !is_locked_item(item));
        }
        let core = if let Some(index) = self
            .groups
            .iter()
            .position(|group| group.name == CORE_GROUP)
        {
            &mut self.groups[index]
        } else {
            self.groups.insert(
                0,
                SelectedOffsetGroup {
                    name: CORE_GROUP.into(),
                    items: Vec::new(),
                },
            );
            &mut self.groups[0]
        };
        core.items = CORE_ITEMS.into_iter().map(str::to_owned).collect();
        self.item_settings.retain(|item, _| !is_locked_item(item));
        self.ensure_unassigned_group();
        if let Some(index) = self
            .groups
            .iter()
            .position(|group| group.name == UNASSIGNED_GROUP)
        {
            let unassigned = self.groups.remove(index);
            self.groups.push(unassigned);
        }
    }

    pub fn assign_to_group(&mut self, item: &str, group_name: &str) -> anyhow::Result<bool> {
        self.validate_structure()?;
        if !self.groups.iter().any(|group| group.name == group_name) {
            anyhow::bail!("Selected Offset Layout group '{group_name}' does not exist");
        }
        if self.groups.iter().any(|group| {
            group.name == group_name && group.items.iter().any(|candidate| candidate == item)
        }) {
            return Ok(false);
        }

        let mut candidate = self.clone();
        for group in &mut candidate.groups {
            group.items.retain(|candidate| candidate != item);
        }
        candidate
            .groups
            .iter_mut()
            .find(|group| group.name == group_name)
            .expect("group existence checked above")
            .items
            .push(item.into());
        candidate.validate_structure()?;
        *self = candidate;
        Ok(true)
    }

    pub fn rename_item(&mut self, old: &str, new: &str) -> anyhow::Result<()> {
        if is_locked_item(old) {
            anyhow::bail!("locked Core item '{old}' cannot be renamed");
        }
        let mut candidate = self.clone();
        let item = candidate
            .groups
            .iter_mut()
            .flat_map(|group| group.items.iter_mut())
            .find(|item| item.as_str() == old)
            .with_context(|| format!("Selected Offset Layout does not contain item '{old}'"))?;
        *item = new.into();
        if let Some(settings) = candidate.item_settings.remove(old) {
            candidate.item_settings.insert(new.into(), settings);
        }
        candidate.prune_default_settings();
        candidate.validate_structure()?;
        *self = candidate;
        Ok(())
    }

    pub fn remove_item(&mut self, item: &str) -> anyhow::Result<()> {
        if is_locked_item(item) {
            anyhow::bail!("locked Core item '{item}' cannot be removed");
        }
        for group in &mut self.groups {
            group.items.retain(|candidate| candidate != item);
        }
        self.item_settings.remove(item);
        Ok(())
    }

    pub fn add_group(&mut self, name: String) -> anyhow::Result<()> {
        validate_group_name(&name)?;
        if self
            .groups
            .iter()
            .any(|group| group.name.eq_ignore_ascii_case(&name))
        {
            anyhow::bail!("Selected Offset Layout group '{name}' already exists");
        }
        let unassigned = self
            .groups
            .iter()
            .position(|group| group.name == UNASSIGNED_GROUP)
            .unwrap_or(self.groups.len());
        self.groups.insert(
            unassigned,
            SelectedOffsetGroup {
                name,
                items: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn rename_group(&mut self, index: usize, name: String) -> anyhow::Result<()> {
        validate_group_name(&name)?;
        let old = self
            .groups
            .get(index)
            .context("Selected Offset Layout group index is out of range")?;
        if old.name == UNASSIGNED_GROUP {
            anyhow::bail!("the reserved Unassigned group cannot be renamed");
        }
        if self
            .groups
            .iter()
            .enumerate()
            .any(|(other, group)| other != index && group.name.eq_ignore_ascii_case(&name))
        {
            anyhow::bail!("Selected Offset Layout group '{name}' already exists");
        }
        self.groups[index].name = name;
        Ok(())
    }

    pub fn remove_group(&mut self, index: usize) -> anyhow::Result<()> {
        let group = self
            .groups
            .get(index)
            .context("Selected Offset Layout group index is out of range")?;
        if group.name == UNASSIGNED_GROUP {
            anyhow::bail!("the reserved Unassigned group cannot be removed");
        }
        if !group.items.is_empty() {
            anyhow::bail!("Selected Offset Layout group '{}' is not empty", group.name);
        }
        self.groups.remove(index);
        Ok(())
    }

    pub fn move_group(&mut self, index: usize, delta: isize) -> anyhow::Result<usize> {
        let group = self
            .groups
            .get(index)
            .context("Selected Offset Layout group index is out of range")?;
        if group.name == UNASSIGNED_GROUP {
            anyhow::bail!("the reserved Unassigned group cannot be moved");
        }
        let last_movable = self
            .groups
            .iter()
            .position(|group| group.name == UNASSIGNED_GROUP)
            .unwrap_or(self.groups.len())
            .saturating_sub(1);
        let target = index.saturating_add_signed(delta).min(last_movable);
        let group = self.groups.remove(index);
        self.groups.insert(target, group);
        Ok(target)
    }

    pub fn move_group_to_boundary(&mut self, index: usize, end: bool) -> anyhow::Result<usize> {
        let group = self
            .groups
            .get(index)
            .context("Selected Offset Layout group index is out of range")?;
        if group.name == UNASSIGNED_GROUP {
            anyhow::bail!("the reserved Unassigned group cannot be moved");
        }
        let target = if end {
            self.groups
                .iter()
                .position(|group| group.name == UNASSIGNED_GROUP)
                .unwrap_or(self.groups.len())
                .saturating_sub(1)
        } else {
            0
        };
        let group = self.groups.remove(index);
        self.groups.insert(target, group);
        Ok(target)
    }

    pub fn move_item(
        &mut self,
        group_index: usize,
        item_index: usize,
        delta: isize,
    ) -> anyhow::Result<usize> {
        let items = &mut self
            .groups
            .get_mut(group_index)
            .context("Selected Offset Layout group index is out of range")?
            .items;
        if item_index >= items.len() {
            anyhow::bail!("Selected Offset Layout item index is out of range");
        }
        let target = item_index
            .saturating_add_signed(delta)
            .min(items.len().saturating_sub(1));
        let item = items.remove(item_index);
        items.insert(target, item);
        Ok(target)
    }

    pub fn move_item_to_boundary(
        &mut self,
        group_index: usize,
        item_index: usize,
        end: bool,
    ) -> anyhow::Result<usize> {
        let items = &mut self
            .groups
            .get_mut(group_index)
            .context("Selected Offset Layout group index is out of range")?
            .items;
        if item_index >= items.len() {
            anyhow::bail!("Selected Offset Layout item index is out of range");
        }
        let target = if end {
            items.len().saturating_sub(1)
        } else {
            0
        };
        let item = items.remove(item_index);
        items.insert(target, item);
        Ok(target)
    }

    pub fn apply_group_item_order(
        &mut self,
        group_name: &str,
        ordered: Vec<String>,
    ) -> anyhow::Result<bool> {
        self.validate_structure()?;
        let group_index = self
            .groups
            .iter()
            .position(|group| group.name == group_name)
            .with_context(|| {
                format!("Selected Offset Layout group '{group_name}' does not exist")
            })?;
        let current = &self.groups[group_index].items;
        let current_members = current.iter().collect::<BTreeSet<_>>();
        let ordered_members = ordered.iter().collect::<BTreeSet<_>>();
        if current.len() != ordered.len() || current_members != ordered_members {
            anyhow::bail!(
                "applied preview order for Layout Group '{group_name}' must contain exactly its current items"
            );
        }
        if *current == ordered {
            return Ok(false);
        }

        let mut candidate = self.clone();
        candidate.groups[group_index].items = ordered;
        candidate.validate_structure()?;
        *self = candidate;
        Ok(true)
    }

    pub fn order_items<T, F>(
        &self,
        planned: &BTreeSet<String>,
        items: Vec<T>,
        name: F,
    ) -> anyhow::Result<Vec<T>>
    where
        F: Fn(&T) -> &str,
    {
        self.validate_plan(planned)?;
        Ok(self
            .group_available_items(items, name)?
            .into_iter()
            .flat_map(|group| group.items)
            .collect())
    }

    pub fn group_available_items<T, F>(
        &self,
        items: Vec<T>,
        name: F,
    ) -> anyhow::Result<Vec<SelectedOffsetGroupProjection<T>>>
    where
        F: Fn(&T) -> &str,
    {
        self.validate_structure()?;
        let item_count = items.len();
        let mut by_name = items
            .into_iter()
            .map(|item| (name(&item).to_owned(), item))
            .collect::<BTreeMap<_, _>>();
        if by_name.len() != item_count {
            anyhow::bail!("available Selected Offset Catalog items contain duplicate names");
        }
        let mut grouped = Vec::with_capacity(self.groups.len());
        for group in &self.groups {
            let mut available = Vec::new();
            for item_name in &group.items {
                if let Some(item) = by_name.remove(item_name) {
                    available.push(item);
                }
            }
            grouped.push(SelectedOffsetGroupProjection {
                name: group.name.clone(),
                items: available,
            });
        }
        if !by_name.is_empty() {
            anyhow::bail!(
                "Selected Offset Layout did not order emitted items: {}",
                by_name.into_keys().collect::<Vec<_>>().join(", ")
            );
        }
        Ok(grouped)
    }

    fn ensure_unassigned_group(&mut self) -> &mut SelectedOffsetGroup {
        if let Some(index) = self
            .groups
            .iter()
            .position(|group| group.name == UNASSIGNED_GROUP)
        {
            return &mut self.groups[index];
        }
        self.groups.push(SelectedOffsetGroup {
            name: UNASSIGNED_GROUP.into(),
            items: Vec::new(),
        });
        self.groups.last_mut().expect("group was just appended")
    }

    fn prune_default_settings(&mut self) {
        self.item_settings
            .retain(|_, settings| settings != &SelectedOffsetItemSettings::default());
    }
}

fn validate_const_output_name(name: &str) -> anyhow::Result<()> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        anyhow::bail!("const output name cannot be empty");
    };
    if !first.is_ascii_uppercase()
        || !chars.all(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || character == '_'
        })
    {
        anyhow::bail!("const output names must use SCREAMING_SNAKE_CASE");
    }
    Ok(())
}

fn validate_function_output_name(name: &str) -> anyhow::Result<()> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        anyhow::bail!("function output name cannot be empty");
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|character| character.is_ascii_alphanumeric() || character == '_')
        || RUST_KEYWORDS.contains(&name)
    {
        anyhow::bail!("function output names must be non-keyword Rust identifiers");
    }
    Ok(())
}

const RUST_KEYWORDS: &[&str] = &[
    "Self", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue",
    "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if",
    "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "union", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

const GENERATED_SUPPORT_VALUE_NAMES: &[&str] = &[
    "GNAMES_ENTRY_POINTER_DECODINGS",
    "GNAMES_ROOT_OPERATIONS",
    "NativeOffset",
    "PropertyOffset",
];

fn validate_group_name(name: &str) -> anyhow::Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed != name {
        anyhow::bail!("Selected Offset Layout group names must be non-empty and trimmed");
    }
    if name == UNASSIGNED_GROUP {
        return Ok(());
    }
    if name.chars().any(char::is_control) {
        anyhow::bail!("Selected Offset Layout group names cannot contain control characters");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_groups_order_available_items_and_preserve_unavailable_slots() {
        let planned = CORE_ITEMS
            .into_iter()
            .chain(["A", "B", DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER])
            .map(str::to_owned)
            .collect();
        let mut layout = SelectedOffsetLayout::default();
        layout.add_group("World".into()).unwrap();
        layout.assign_to_group("A", "World").unwrap();
        layout.assign_to_group("B", "World").unwrap();
        let ordered = layout
            .order_items(&planned, vec!["B", DECRYPT_NAME_NUMBER, "A"], |item| item)
            .unwrap();
        assert_eq!(ordered, vec![DECRYPT_NAME_NUMBER, "A", "B"]);

        let grouped = layout
            .group_available_items(
                vec!["B".to_owned(), DECRYPT_NAME_NUMBER.into(), "A".into()],
                String::as_str,
            )
            .unwrap();
        assert_eq!(grouped[1].name, DECODER_GROUP);
        assert_eq!(grouped[1].items, [DECRYPT_NAME_NUMBER]);
        assert_eq!(grouped[2].name, "World");
        assert_eq!(grouped[2].items, ["A", "B"]);
        assert!(
            layout
                .group_available_items(vec!["OUTSIDE".to_owned()], String::as_str)
                .is_err()
        );
    }

    #[test]
    fn unassigned_and_orphaned_items_fail_closed() {
        let planned = CORE_ITEMS
            .into_iter()
            .chain([DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER, "A"])
            .map(str::to_owned)
            .collect();
        let mut layout = SelectedOffsetLayout::default();
        layout.reconcile(&planned);
        assert!(
            layout
                .validate_plan(&planned)
                .unwrap_err()
                .to_string()
                .contains("Unassigned")
        );
        layout.assign_to_group("A", DECODER_GROUP).unwrap();
        layout.groups[0].items.push("ORPHAN".into());
        assert!(
            layout
                .validate_plan(&planned)
                .unwrap_err()
                .to_string()
                .contains("orphaned")
        );
    }

    #[test]
    fn assignment_is_atomic_and_confirming_the_current_group_is_a_no_op() {
        let mut layout = SelectedOffsetLayout::default();
        layout.add_group("World".into()).unwrap();
        assert!(layout.assign_to_group("A", "World").unwrap());

        let assigned = layout.clone();
        assert!(!layout.assign_to_group("A", "World").unwrap());
        assert_eq!(layout, assigned);

        let error = layout.assign_to_group("A", "Missing").unwrap_err();
        assert!(error.to_string().contains("does not exist"));
        assert_eq!(layout, assigned);
    }

    #[test]
    fn save_review_preserves_duplicate_and_orphaned_items_but_generation_rejects_them() {
        let planned = CORE_ITEMS
            .into_iter()
            .chain([DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER])
            .map(str::to_owned)
            .collect();
        let mut layout = SelectedOffsetLayout::default();
        layout.groups[0].items.push(DECRYPT_NAME_INDEX.into());
        layout.groups[0].items.push("ORPHAN".into());

        layout.validate_plan_for_save(&planned).unwrap();
        let error = layout.validate_plan(&planned).unwrap_err().to_string();
        assert!(error.contains("assigned more than once"));
    }

    #[test]
    fn failed_item_rename_leaves_the_layout_unchanged() {
        let mut layout = SelectedOffsetLayout::default();
        layout.add_group("World".into()).unwrap();
        layout.assign_to_group("A", "World").unwrap();
        let before = layout.clone();

        let error = layout.rename_item("A", DECRYPT_NAME_INDEX).unwrap_err();
        assert!(error.to_string().contains("assigned more than once"));
        assert_eq!(layout, before);
    }

    #[test]
    fn unassigned_is_fixed_last_and_manual_moves_stay_inside_their_scope() {
        let mut layout = SelectedOffsetLayout::default();
        layout.add_group("World".into()).unwrap();
        layout.add_group("Actor".into()).unwrap();
        layout.assign_to_group("A", "Actor").unwrap();
        layout.assign_to_group("B", "Actor").unwrap();

        assert_eq!(layout.move_group_to_boundary(3, false).unwrap(), 0);
        assert_eq!(layout.groups[0].name, "Actor");
        assert_eq!(layout.groups.last().unwrap().name, UNASSIGNED_GROUP);
        assert!(layout.move_group_to_boundary(4, false).is_err());

        assert_eq!(layout.move_item_to_boundary(0, 0, true).unwrap(), 1);
        assert_eq!(layout.groups[0].items, ["B", "A"]);
        assert_eq!(
            layout.groups[2].items,
            [DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER]
        );
    }

    #[test]
    fn applying_a_preview_order_requires_the_same_group_membership() {
        let mut layout = SelectedOffsetLayout::default();
        layout.add_group("World".into()).unwrap();
        layout.assign_to_group("B", "World").unwrap();
        layout.assign_to_group("A", "World").unwrap();

        assert!(
            layout
                .apply_group_item_order("World", vec!["A".into(), "B".into()])
                .unwrap()
        );
        assert_eq!(layout.groups[2].items, ["A", "B"]);
        assert!(
            !layout
                .apply_group_item_order("World", vec!["A".into(), "B".into()])
                .unwrap()
        );

        let before = layout.clone();
        assert!(
            layout
                .apply_group_item_order("World", vec!["A".into(), "C".into()])
                .is_err()
        );
        assert_eq!(layout, before);
    }

    #[test]
    fn locked_core_items_cannot_be_deleted_or_renamed_but_can_move_and_reorder() {
        let mut layout = SelectedOffsetLayout::default();
        let before = layout.clone();
        assert!(layout.remove_item("GNAMES").is_err());
        assert_eq!(layout, before);
        assert!(layout.rename_item("GNAMES", "NAMES").is_err());
        assert_eq!(layout, before);

        assert!(layout.assign_to_group("GNAMES", DECODER_GROUP).unwrap());
        let decoder = layout
            .groups
            .iter()
            .position(|group| group.name == DECODER_GROUP)
            .unwrap();
        let index = layout.groups[decoder]
            .items
            .iter()
            .position(|item| item == "GNAMES")
            .unwrap();
        layout.move_item_to_boundary(decoder, index, false).unwrap();
        assert_eq!(layout.groups[decoder].items.first().unwrap(), "GNAMES");
    }

    #[test]
    fn per_item_publication_settings_keep_identity_separate_from_output() {
        let mut layout = SelectedOffsetLayout::default();
        layout.add_group("Optional".into()).unwrap();
        layout.assign_to_group("ACTORS_ARRAY", "Optional").unwrap();

        assert!(
            layout
                .set_output_name(DECRYPT_NAME_INDEX, "DecodeNameIndex".into())
                .unwrap()
        );
        assert!(
            layout
                .set_output_name("ACTORS_ARRAY", "PLAYER_ACTORS".into())
                .unwrap()
        );
        assert!(
            layout
                .set_enabled("ACTORS_ARRAY", false, &BTreeSet::new())
                .unwrap()
        );

        assert_eq!(layout.output_name(DECRYPT_NAME_INDEX), "DecodeNameIndex");
        assert_eq!(layout.output_name("ACTORS_ARRAY"), "PLAYER_ACTORS");
        assert!(!layout.is_enabled("ACTORS_ARRAY"));
        assert!(layout.item_keys().contains("ACTORS_ARRAY"));

        let encoded = toml::to_string_pretty(&layout).unwrap();
        let decoded: SelectedOffsetLayout = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded, layout);

        let projected = layout.enabled_projection(&layout.item_keys());
        assert!(!projected.item_keys().contains("ACTORS_ARRAY"));
        assert_eq!(projected.output_name(DECRYPT_NAME_INDEX), "DecodeNameIndex");
    }

    #[test]
    fn output_settings_validate_kind_uniqueness_and_required_rows() {
        let mut layout = SelectedOffsetLayout::default();
        layout.add_group("Optional".into()).unwrap();
        layout.assign_to_group("ACTORS_ARRAY", "Optional").unwrap();
        layout
            .assign_to_group("ACTOR_CONTAINER", "Optional")
            .unwrap();

        assert!(
            layout
                .set_output_name(DECRYPT_NAME_INDEX, "not-valid!".into())
                .is_err()
        );
        assert!(
            layout
                .set_output_name(DECRYPT_NAME_INDEX, "PropertyOffset".into())
                .unwrap_err()
                .to_string()
                .contains("reserved")
        );
        assert!(
            layout
                .set_output_name("ACTORS_ARRAY", "ActorsArray".into())
                .is_err()
        );
        assert!(
            layout
                .set_output_name("ACTORS_ARRAY", "GNAMES_ROOT_OPERATIONS".into())
                .unwrap_err()
                .to_string()
                .contains("reserved")
        );
        layout
            .set_output_name("ACTORS_ARRAY", "PLAYER_ACTORS".into())
            .unwrap();
        assert!(
            layout
                .set_output_name("ACTOR_CONTAINER", "PLAYER_ACTORS".into())
                .unwrap_err()
                .to_string()
                .contains("shared")
        );

        let required = [DECRYPT_NAME_INDEX.to_owned()].into_iter().collect();
        assert!(
            layout
                .set_enabled(DECRYPT_NAME_INDEX, false, &required)
                .unwrap_err()
                .to_string()
                .contains("required")
        );
        assert!(layout.is_enabled(DECRYPT_NAME_INDEX));
        assert!(layout.set_output_name("GNAMES", "NAMES".into()).is_err());
    }
}
