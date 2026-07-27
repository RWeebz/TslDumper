use crate::canonical_names::{CanonicalDisplayProjection, CanonicalIdentity};
use crate::offset_generator::{
    ReflectionSelection, ReflectionSelector, SelectionManifest, SelectionResolution,
    classify_manifest, save_manifest, suggested_alias, validate_alias,
};
use crate::runtime_selection::{RuntimeDiscoveryRequest, RuntimeDiscoveryTargetId};
use crate::sdk_snapshot::{
    AggregateIdentity, BoundaryKind, SdkCapabilities, SdkDeclarationIdentity,
    SdkDeclarationRelationship, SdkDeclarationRelationshipKind, SdkDeclarationRelationshipOutcome,
    SdkFunction, SdkFunctionIdentity, SdkSelector, SdkSnapshot,
};
use crate::selected_layout::{SelectedOffsetLayout, UNASSIGNED_GROUP};
use anyhow::Context;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseEvent,
    MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use std::collections::BTreeSet;
use std::io::Stdout;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Browser,
    Saved,
    Details,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrowserSort {
    Declaration,
    Name,
    Offset,
    Type,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SavedView {
    Layout,
    Targets,
    Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayoutSort {
    Layout,
    Name,
    Value,
    Source,
    Status,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AliasAction {
    Add(Vec<SdkSelector>),
    Rename(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum InputMode {
    Normal,
    Search(String),
    Alias {
        buffer: String,
        action: AliasAction,
    },
    GroupName {
        buffer: String,
        rename: Option<usize>,
    },
    GroupPicker(GroupPickerState),
    LayoutGrab(LayoutGrabState),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupPickerState {
    item: String,
    current_group: String,
    filter: String,
    highlighted: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LayoutGrabState {
    original_layout: SelectedOffsetLayout,
    anchor: LayoutSelectionAnchor,
    original_dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LayoutSelectionAnchor {
    Group(String),
    Item(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserRow {
    pub selector: SdkSelector,
    pub display_name: String,
    pub cpp_type: String,
    pub offset: u32,
    pub size: u32,
    pub boundary: BoundaryKind,
    pub target: Option<AggregateIdentity>,
    pub inherited: bool,
    pub inheritance_distance: usize,
    pub ancestor_chain: Vec<AggregateIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserNode {
    Package(String),
    Aggregate {
        identity: AggregateIdentity,
        cpp_name: String,
    },
    Metaclass {
        owner: AggregateIdentity,
        name: String,
    },
    Relationship(SdkDeclarationRelationship),
    DeclarationSection {
        browsed: AggregateIdentity,
        owner: AggregateIdentity,
        inheritance_distance: usize,
        ancestor_chain: Vec<AggregateIdentity>,
    },
    Property(BrowserRow),
    Function {
        owner: AggregateIdentity,
        function: SdkFunction,
        display_name: String,
        inheritance_distance: usize,
        ancestor_chain: Vec<AggregateIdentity>,
        override_relationship: SdkDeclarationRelationship,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserTreeRow {
    pub depth: u16,
    pub node: BrowserNode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LayoutRow {
    Group {
        group_index: usize,
        name: String,
    },
    Item {
        group_index: usize,
        item_index: usize,
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct DeclarationSectionKey {
    browsed: AggregateIdentity,
    owner: AggregateIdentity,
}

impl LayoutRow {
    fn anchor(&self) -> LayoutSelectionAnchor {
        match self {
            Self::Group { name, .. } => LayoutSelectionAnchor::Group(name.clone()),
            Self::Item { name, .. } => LayoutSelectionAnchor::Item(name.clone()),
        }
    }
}

impl BrowserRow {
    fn searchable(&self) -> String {
        let chain = self
            .ancestor_chain
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" -> ");
        format!(
            "{package} package:{package} {kind} {owner} owner:{owner} {display} canonical:{display} {property} property:{property} raw:{property} {cpp_type} type:{cpp_type} 0x{offset:X} offset:0x{offset:X} {offset} ancestor:{chain}",
            package = self.selector.package,
            kind = self.selector.owner_kind,
            owner = self.selector.owner,
            display = self.display_name,
            property = self.selector.property,
            cpp_type = self.cpp_type,
            offset = self.offset,
        )
        .to_ascii_lowercase()
    }
}

pub struct TuiState {
    index: SdkSnapshot,
    presentation: CanonicalDisplayProjection,
    capabilities: SdkCapabilities,
    pub manifest: SelectionManifest,
    pub resolutions: Vec<SelectionResolution>,
    pub browser_rows: Vec<BrowserTreeRow>,
    filtered_rows: Vec<usize>,
    search: String,
    expanded_packages: BTreeSet<String>,
    expanded_aggregates: BTreeSet<AggregateIdentity>,
    collapsed_declaration_sections: BTreeSet<DeclarationSectionKey>,
    collapsed_layout_groups: BTreeSet<String>,
    current_owner: Option<AggregateIdentity>,
    relationship_focus: Option<AggregateIdentity>,
    breadcrumbs: Vec<SdkSelector>,
    accumulated_offset: u64,
    browser_selection: usize,
    saved_selection: usize,
    layout_selection: Option<LayoutSelectionAnchor>,
    browser_top: usize,
    saved_top: usize,
    details_scroll: u16,
    browser_capacity: usize,
    saved_capacity: usize,
    details_capacity: usize,
    browser_area: Rect,
    saved_area: Rect,
    details_area: Rect,
    browser_sort: BrowserSort,
    saved_view: SavedView,
    layout_sort: LayoutSort,
    active_pane: Pane,
    input_mode: InputMode,
    pub dirty: bool,
    pub quit_confirmation: bool,
    pub message: String,
    should_quit: bool,
    manifest_path: PathBuf,
    output_path: PathBuf,
    runtime_selection_mode: bool,
    exit_action: Option<RuntimeSelectionAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeSelectionAction {
    SaveOnly(RuntimeDiscoveryRequest),
    SaveAndContinue(RuntimeDiscoveryRequest),
}

impl TuiState {
    pub fn new(
        index: SdkSnapshot,
        manifest: SelectionManifest,
        manifest_path: PathBuf,
        output_path: PathBuf,
    ) -> Self {
        Self::new_with_presentation(
            index,
            CanonicalDisplayProjection::raw(),
            manifest,
            manifest_path,
            output_path,
        )
    }

    pub fn new_with_presentation(
        index: SdkSnapshot,
        presentation: CanonicalDisplayProjection,
        manifest: SelectionManifest,
        manifest_path: PathBuf,
        output_path: PathBuf,
    ) -> Self {
        let capabilities = index.capabilities();
        let resolutions = classify_manifest(&index, &manifest);
        let layout_selection = manifest
            .layout
            .groups
            .first()
            .map(|group| LayoutSelectionAnchor::Group(group.name.clone()));
        let mut state = Self {
            index,
            presentation,
            capabilities,
            manifest,
            resolutions,
            browser_rows: Vec::new(),
            filtered_rows: Vec::new(),
            search: String::new(),
            expanded_packages: BTreeSet::new(),
            expanded_aggregates: BTreeSet::new(),
            collapsed_declaration_sections: BTreeSet::new(),
            collapsed_layout_groups: BTreeSet::new(),
            current_owner: None,
            relationship_focus: None,
            breadcrumbs: Vec::new(),
            accumulated_offset: 0,
            browser_selection: 0,
            saved_selection: 0,
            layout_selection,
            browser_top: 0,
            saved_top: 0,
            details_scroll: 0,
            browser_capacity: 1,
            saved_capacity: 1,
            details_capacity: 1,
            browser_area: Rect::default(),
            saved_area: Rect::default(),
            details_area: Rect::default(),
            browser_sort: BrowserSort::Declaration,
            saved_view: SavedView::Layout,
            layout_sort: LayoutSort::Layout,
            active_pane: Pane::Browser,
            input_mode: InputMode::Normal,
            dirty: false,
            quit_confirmation: false,
            message: String::new(),
            should_quit: false,
            manifest_path,
            output_path,
            runtime_selection_mode: false,
            exit_action: None,
        };
        state.rebuild_browser();
        state.message = format!("loaded {}", state.index.authority_model.label());
        state
    }

    pub fn new_for_runtime_selection(
        index: SdkSnapshot,
        manifest: SelectionManifest,
        manifest_path: PathBuf,
    ) -> Self {
        let mut state = Self::new(index, manifest, manifest_path, PathBuf::new());
        state.runtime_selection_mode = true;
        state
    }

    fn apply_migration_notice(&mut self, migrated_from_schema: Option<u32>) {
        let Some(schema) = migrated_from_schema else {
            return;
        };
        self.dirty = true;
        self.active_pane = Pane::Saved;
        self.saved_view = SavedView::Layout;
        self.message = format!(
            "schema-{schema} manifest loaded for schema-{} review; assign every Unassigned item before generation and save explicitly",
            crate::offset_generator::SELECTION_SCHEMA_VERSION
        );
    }

    pub fn selected_browser_row(&self) -> Option<&BrowserRow> {
        self.filtered_rows
            .get(self.browser_selection)
            .and_then(|index| self.browser_rows.get(*index))
            .and_then(|row| match &row.node {
                BrowserNode::Property(property) => Some(property),
                BrowserNode::Package(_)
                | BrowserNode::Aggregate { .. }
                | BrowserNode::Metaclass { .. }
                | BrowserNode::Relationship(_)
                | BrowserNode::DeclarationSection { .. }
                | BrowserNode::Function { .. } => None,
            })
    }

    fn active_path(&self) -> Option<Vec<SdkSelector>> {
        let mut path = self.breadcrumbs.clone();
        path.push(self.selected_browser_row()?.selector.clone());
        Some(path)
    }

    fn rebuild_browser(&mut self) {
        self.browser_rows.clear();
        let identities = if let Some(identity) = self
            .current_owner
            .as_ref()
            .or(self.relationship_focus.as_ref())
        {
            vec![identity.clone()]
        } else {
            self.index
                .aggregates()
                .map(|aggregate| aggregate.identity())
                .collect()
        };
        let mut by_package = std::collections::BTreeMap::<
            String,
            Vec<(AggregateIdentity, String, Vec<BrowserTreeRow>)>,
        >::new();
        for identity in identities {
            let Some(aggregate) = self.index.aggregate(&identity) else {
                continue;
            };
            let aggregate_source = SdkDeclarationIdentity::Aggregate(identity.clone());
            let mut children = vec![BrowserTreeRow {
                depth: 2,
                node: BrowserNode::Metaclass {
                    owner: identity.clone(),
                    name: aggregate.metaclass.clone(),
                },
            }];
            children.extend(
                self.index
                    .declaration_relationships
                    .iter()
                    .filter(|relationship| {
                        relationship.source == aggregate_source
                            && matches!(
                                relationship.kind,
                                SdkDeclarationRelationshipKind::Extends
                                    | SdkDeclarationRelationshipKind::Implements
                            )
                    })
                    .cloned()
                    .map(|relationship| BrowserTreeRow {
                        depth: 2,
                        node: BrowserNode::Relationship(relationship),
                    }),
            );
            for section in self.index.declaration_sections(&identity) {
                let owner = section.aggregate.identity();
                let section_key = DeclarationSectionKey {
                    browsed: identity.clone(),
                    owner: owner.clone(),
                };
                children.push(BrowserTreeRow {
                    depth: 2,
                    node: BrowserNode::DeclarationSection {
                        browsed: identity.clone(),
                        owner: owner.clone(),
                        inheritance_distance: section.inheritance_distance,
                        ancestor_chain: section.ancestor_chain.clone(),
                    },
                });
                if self.search.is_empty()
                    && self.collapsed_declaration_sections.contains(&section_key)
                {
                    continue;
                }
                let mut declarations = section
                    .aggregate
                    .properties
                    .iter()
                    .map(|property| {
                        let canonical_identity = CanonicalIdentity::Property {
                            owner: owner.clone(),
                            raw_name: property.name.clone(),
                            offset: property.offset,
                        };
                        BrowserNode::Property(BrowserRow {
                            selector: SdkSelector {
                                package: section.aggregate.package.clone(),
                                owner_kind: section.aggregate.kind,
                                owner: section.aggregate.name.clone(),
                                property: property.name.clone(),
                            },
                            display_name: self
                                .presentation
                                .display(&canonical_identity)
                                .unwrap_or(&property.name)
                                .to_owned(),
                            cpp_type: property.cpp_type.clone(),
                            offset: property.offset,
                            size: property.size,
                            boundary: property.normalized_type.boundary,
                            target: property.normalized_type.target.clone(),
                            inherited: section.inheritance_distance > 0,
                            inheritance_distance: section.inheritance_distance,
                            ancestor_chain: section.ancestor_chain.clone(),
                        })
                    })
                    .collect::<Vec<_>>();
                declarations.extend(section.aggregate.functions.iter().map(|function| {
                    let function_identity = SdkFunctionIdentity {
                        owner: owner.clone(),
                        name: function.name.clone(),
                    };
                    let function_source =
                        SdkDeclarationIdentity::Function(function_identity.clone());
                    let override_relationship = self
                        .index
                        .relationships(&function_source, SdkDeclarationRelationshipKind::Overrides)
                        .into_iter()
                        .next()
                        .cloned()
                        .unwrap_or_else(|| {
                            SdkDeclarationRelationship::missing(
                                SdkDeclarationRelationshipKind::Overrides,
                                function_source,
                                "SDK index has no exact function override evidence",
                            )
                        });
                    BrowserNode::Function {
                        owner: owner.clone(),
                        function: function.clone(),
                        display_name: self
                            .presentation
                            .display(&CanonicalIdentity::Function {
                                identity: function_identity,
                            })
                            .unwrap_or(&function.name)
                            .to_owned(),
                        inheritance_distance: section.inheritance_distance,
                        ancestor_chain: section.ancestor_chain.clone(),
                        override_relationship,
                    }
                }));
                sort_browser_declarations(&mut declarations, self.browser_sort);
                children.extend(
                    declarations
                        .into_iter()
                        .map(|node| BrowserTreeRow { depth: 3, node }),
                );
            }
            let aggregate_display = self
                .presentation
                .display(&CanonicalIdentity::Aggregate {
                    identity: identity.clone(),
                })
                .unwrap_or(&aggregate.cpp_name)
                .to_owned();
            if !browser_aggregate_matches(
                &identity,
                &aggregate_display,
                &aggregate.metaclass,
                &children,
                &self.search,
            ) {
                continue;
            }
            by_package
                .entry(identity.package.clone())
                .or_default()
                .push((identity, aggregate_display, children));
        }
        for (package, mut aggregates) in by_package {
            aggregates
                .sort_by(|left, right| (&left.1, &left.0.owner).cmp(&(&right.1, &right.0.owner)));
            self.browser_rows.push(BrowserTreeRow {
                depth: 0,
                node: BrowserNode::Package(package.clone()),
            });
            let package_expanded = !self.search.is_empty()
                || self.current_owner.is_some()
                || self.relationship_focus.is_some()
                || self.expanded_packages.contains(&package);
            if !package_expanded {
                continue;
            }
            for (identity, cpp_name, children) in aggregates {
                self.browser_rows.push(BrowserTreeRow {
                    depth: 1,
                    node: BrowserNode::Aggregate {
                        identity: identity.clone(),
                        cpp_name,
                    },
                });
                let aggregate_expanded = !self.search.is_empty()
                    || self.current_owner.is_some()
                    || self.relationship_focus.is_some()
                    || self.expanded_aggregates.contains(&identity);
                if aggregate_expanded {
                    self.browser_rows.extend(children);
                }
            }
        }
        self.apply_filter();
    }

    fn apply_filter(&mut self) {
        self.filtered_rows = (0..self.browser_rows.len()).collect();
        self.browser_selection = self
            .browser_selection
            .min(self.filtered_rows.len().saturating_sub(1));
        self.browser_top = self.browser_top.min(self.browser_selection);
    }

    fn refresh_resolutions(&mut self) {
        self.resolutions = classify_manifest(&self.index, &self.manifest);
        if self.saved_view == SavedView::Layout {
            self.restore_layout_selection();
        } else {
            self.saved_selection = self
                .saved_selection
                .min(self.saved_item_count().saturating_sub(1));
        }
    }

    #[cfg(test)]
    pub fn add_selected_with_alias(&mut self, alias: String) -> anyhow::Result<()> {
        let path = self.active_path().context("no SDK property is selected")?;
        self.add_path_with_alias(path, alias)
    }

    fn add_path_with_alias(&mut self, path: Vec<SdkSelector>, alias: String) -> anyhow::Result<()> {
        if !self.capabilities.select_reflected_properties {
            anyhow::bail!("the loaded SDK authority cannot select reflected properties");
        }
        self.validate_unique_alias(&alias, None)?;
        let alias_key = alias.clone();
        self.manifest.reflection.push(ReflectionSelection {
            name: alias,
            selector: ReflectionSelector::ExactPath { path },
        });
        self.manifest.reconcile_layout()?;
        self.collapsed_layout_groups.remove(UNASSIGNED_GROUP);
        self.layout_selection = Some(LayoutSelectionAnchor::Item(alias_key));
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    pub fn rename_saved(&mut self, index: usize, alias: String) -> anyhow::Result<()> {
        self.validate_unique_alias(&alias, Some(index))?;
        let old = self
            .manifest
            .reflection
            .get(index)
            .context("saved selector index is out of range")?
            .name
            .clone();
        self.manifest.layout.rename_item(&old, &alias)?;
        self.manifest.reflection[index].name = alias.clone();
        if self.layout_selection == Some(LayoutSelectionAnchor::Item(old)) {
            self.layout_selection = Some(LayoutSelectionAnchor::Item(alias));
        }
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    fn validate_unique_alias(&self, alias: &str, except: Option<usize>) -> anyhow::Result<()> {
        validate_alias(alias)?;
        if self
            .manifest
            .reflection
            .iter()
            .enumerate()
            .any(|(index, entry)| Some(index) != except && entry.name == alias)
        {
            anyhow::bail!("alias '{alias}' is already saved");
        }
        Ok(())
    }

    pub fn retarget_saved_to_selected(&mut self, index: usize) -> anyhow::Result<()> {
        let path = self.active_path().context("no SDK property is selected")?;
        let entry = self
            .manifest
            .reflection
            .get_mut(index)
            .context("saved selector index is out of range")?;
        entry.selector = ReflectionSelector::ExactPath { path };
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    pub fn remove_saved(&mut self, index: usize) -> anyhow::Result<()> {
        if index >= self.manifest.reflection.len() {
            anyhow::bail!("saved selector index is out of range");
        }
        let removed_name = self.manifest.reflection[index].name.clone();
        let containing_group = self
            .group_containing_item(&removed_name)
            .map(|(_, name)| name);
        let removed = self.manifest.reflection.remove(index);
        self.manifest.layout.remove_item(&removed.name);
        if self.layout_selection == Some(LayoutSelectionAnchor::Item(removed_name)) {
            self.layout_selection = containing_group.map(LayoutSelectionAnchor::Group);
        }
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    pub fn toggle_runtime_target(
        &mut self,
        target: RuntimeDiscoveryTargetId,
    ) -> anyhow::Result<()> {
        if !self.capabilities.select_runtime_targets {
            anyhow::bail!(
                "{} cannot select Runtime Discovery Targets; use a Current-Invocation Semantic Authority SDK index",
                self.index.authority_model.label()
            );
        }
        if !self.manifest.runtime_targets.remove(&target) {
            self.manifest.runtime_targets.insert(target);
        }
        self.manifest.runtime_request()?.validate()?;
        self.manifest.reconcile_layout()?;
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    pub fn toggle_local_player_compatibility(&mut self) {
        if !self.capabilities.select_runtime_targets {
            self.message = format!(
                "{} cannot enable runtime compatibility aliases; use a Current-Invocation Semantic Authority SDK index",
                self.index.authority_model.label()
            );
            return;
        }
        self.manifest.compatibility.local_player_alias =
            !self.manifest.compatibility.local_player_alias;
        if let Err(error) = self.manifest.reconcile_layout() {
            self.message = error.to_string();
        }
        self.dirty = true;
    }

    pub fn navigate_selected(&mut self) -> anyhow::Result<()> {
        let node = self
            .filtered_rows
            .get(self.browser_selection)
            .and_then(|index| self.browser_rows.get(*index))
            .map(|row| row.node.clone())
            .context("no SDK tree node is selected")?;
        let row = match node {
            BrowserNode::Package(package) => {
                if !self.expanded_packages.remove(&package) {
                    self.expanded_packages.insert(package);
                }
                self.rebuild_browser();
                return Ok(());
            }
            BrowserNode::Aggregate { identity, .. } => {
                if !self.expanded_aggregates.remove(&identity) {
                    self.expanded_aggregates.insert(identity);
                }
                self.rebuild_browser();
                return Ok(());
            }
            BrowserNode::Metaclass { .. } => {
                anyhow::bail!(
                    "reflection metaclass is an aggregate fact, not a navigable relationship"
                )
            }
            BrowserNode::Relationship(relationship) => {
                let target = relationship.outcome.resolved_target().with_context(|| {
                    relationship
                        .outcome
                        .diagnostic()
                        .unwrap_or("relationship has no resolved target")
                        .to_owned()
                })?;
                let SdkDeclarationIdentity::Aggregate(target) = target else {
                    anyhow::bail!("only aggregate relationship endpoints are navigable here");
                };
                let target = target.clone();
                self.search.clear();
                self.breadcrumbs.clear();
                self.accumulated_offset = 0;
                self.current_owner = None;
                self.relationship_focus = Some(target.clone());
                self.expanded_packages.insert(target.package.clone());
                self.expanded_aggregates.insert(target.clone());
                self.rebuild_browser();
                self.browser_selection = self
                    .filtered_rows
                    .iter()
                    .position(|row_index| {
                        matches!(
                            &self.browser_rows[*row_index].node,
                            BrowserNode::Aggregate { identity, .. } if *identity == target
                        )
                    })
                    .unwrap_or(0);
                self.browser_top = self.browser_selection;
                self.message = format!("navigated exact {} target {target}", relationship.kind);
                return Ok(());
            }
            BrowserNode::DeclarationSection { browsed, owner, .. } => {
                let key = DeclarationSectionKey { browsed, owner };
                if !self.collapsed_declaration_sections.remove(&key) {
                    self.collapsed_declaration_sections.insert(key);
                }
                self.rebuild_browser();
                return Ok(());
            }
            BrowserNode::Function { .. } => {
                anyhow::bail!("function declarations have no composable offset boundary")
            }
            BrowserNode::Property(row) => row,
        };
        if row.boundary != BoundaryKind::InlineStruct {
            anyhow::bail!(
                "{}",
                row.boundary
                    .composition_block_reason()
                    .unwrap_or("property cannot be traversed")
            );
        }
        let target = row.target.context("inline struct target is unresolved")?;
        self.accumulated_offset = self
            .accumulated_offset
            .checked_add(row.offset as u64)
            .context("breadcrumb offset overflow")?;
        self.breadcrumbs.push(row.selector);
        self.relationship_focus = None;
        self.expanded_packages.insert(target.package.clone());
        self.expanded_aggregates.insert(target.clone());
        self.current_owner = Some(target);
        self.browser_selection = 0;
        self.rebuild_browser();
        Ok(())
    }

    pub fn breadcrumb_back(&mut self) {
        if self.breadcrumbs.pop().is_none() {
            if self.relationship_focus.take().is_some() {
                self.rebuild_browser();
            }
            return;
        }
        self.accumulated_offset = self
            .breadcrumbs
            .iter()
            .filter_map(|step| {
                self.index
                    .exact_matches(step)
                    .first()
                    .map(|value| value.property.offset as u64)
            })
            .sum();
        self.current_owner = self.breadcrumbs.last().and_then(|step| {
            self.index
                .exact_matches(step)
                .first()
                .and_then(|value| value.property.normalized_type.target.clone())
        });
        self.rebuild_browser();
    }

    #[cfg(test)]
    pub fn set_search(&mut self, value: String) {
        self.search = value;
        self.rebuild_browser();
    }

    pub fn save_only(&mut self) -> anyhow::Result<()> {
        save_manifest(&self.manifest_path, &self.manifest)?;
        self.dirty = false;
        self.message = format!("saved {}", self.manifest_path.display());
        Ok(())
    }

    pub fn save_generate(&mut self) -> anyhow::Result<()> {
        save_manifest(&self.manifest_path, &self.manifest)?;
        crate::selected_publication::generate_artifacts(
            &self.index,
            &self.manifest,
            &self.output_path,
        )?;
        self.dirty = false;
        self.refresh_resolutions();
        self.message = format!(
            "saved manifest and generated {} plus {}",
            self.output_path.display(),
            crate::selected_publication::runtime_sdk_path_for(&self.output_path).display()
        );
        Ok(())
    }

    pub fn save_and_stop(&mut self) -> anyhow::Result<()> {
        self.save_only()?;
        let request = self.manifest.runtime_request()?;
        self.exit_action = Some(RuntimeSelectionAction::SaveOnly(request));
        self.should_quit = true;
        Ok(())
    }

    pub fn save_and_continue(&mut self) -> anyhow::Result<()> {
        save_manifest(&self.manifest_path, &self.manifest)?;
        let request = self.manifest.runtime_request()?;
        self.dirty = false;
        self.exit_action = Some(RuntimeSelectionAction::SaveAndContinue(request));
        self.should_quit = true;
        Ok(())
    }

    fn target_lines(&self) -> Vec<String> {
        let request = self
            .manifest
            .runtime_request()
            .unwrap_or_else(|_| RuntimeDiscoveryRequest::empty());
        RuntimeDiscoveryTargetId::ALL
            .into_iter()
            .map(|target| {
                let selected = self.manifest.runtime_targets.contains(&target);
                let dependencies = request
                    .prerequisites(target)
                    .into_iter()
                    .map(RuntimeDiscoveryTargetId::label)
                    .collect::<Vec<_>>();
                let aliases = target.canonical_aliases().join(", ");
                format!(
                    "[{}] target {} | prerequisites: {} | aliases: {}{}{}",
                    if selected { "x" } else { " " },
                    target.label(),
                    if dependencies.is_empty() {
                        "none".into()
                    } else {
                        format!("{} (automatic/read-only)", dependencies.join(", "))
                    },
                    aliases,
                    if target == RuntimeDiscoveryTargetId::ActorList {
                        " | CURRENT_LEVEL property; ACTOR_CONTAINER/ACTORS_ARRAY runtime"
                    } else {
                        " | property aliases; typed live recipe optional"
                    },
                    if self.capabilities.select_runtime_targets {
                        ""
                    } else {
                        " | DISABLED: requires Current-Invocation Semantic Authority / Runtime Semantic Discovery"
                    },
                )
            })
            .collect()
    }

    #[cfg(test)]
    fn automatic_lines(&self) -> Vec<String> {
        let mut lines = self.target_lines();
        lines.push(format!(
            "[{}] compatibility LOCAL_PLAYER (deprecated alias of LOCAL_PLAYERS)",
            if self.manifest.compatibility.local_player_alias {
                "x"
            } else {
                " "
            }
        ));
        lines.extend(
            self.index
                .bootstrap_discoveries
                .iter()
                .map(|record| {
                    format!(
                        "[auto/read-only] bootstrap {:?} status={}",
                        record.id(),
                        record.status_name()
                    )
                })
                .collect::<Vec<_>>(),
        );
        lines.extend(self.index.runtime_discoveries.iter().map(|record| {
            let status = record.outcome.status();
            match record.outcome.value() {
                Some(value) => format!(
                    "[auto/read-only] runtime {:?} status={status:?} value={value:?}",
                    record.id
                ),
                None => format!("[auto/read-only] runtime {:?} status={status:?}", record.id),
            }
        }));
        lines
    }

    fn evidence_lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "[authority] {}",
            self.index.authority_model.label()
        )];
        lines.extend(
            self.index
                .bootstrap_discoveries
                .iter()
                .map(|record| {
                    format!(
                        "[bootstrap] {:?} | status={} | source=Bootstrap semantic discovery",
                        record.id(),
                        record.status_name()
                    )
                })
                .collect::<Vec<_>>(),
        );
        lines.extend(self.index.runtime_discoveries.iter().map(|record| {
            format!(
                "[runtime] {:?} | status={:?} | source=Runtime semantic discovery",
                record.id,
                record.outcome.status()
            )
        }));
        lines
    }

    fn layout_rows(&self) -> Vec<LayoutRow> {
        let mut rows = Vec::new();
        for (group_index, group) in self.manifest.layout.groups.iter().enumerate() {
            rows.push(LayoutRow::Group {
                group_index,
                name: group.name.clone(),
            });
            if self.collapsed_layout_groups.contains(&group.name) {
                continue;
            }
            let mut items = group
                .items
                .iter()
                .enumerate()
                .map(|(item_index, name)| (item_index, name.clone()))
                .collect::<Vec<_>>();
            match self.layout_sort {
                LayoutSort::Layout => {}
                LayoutSort::Name => items.sort_by(|left, right| left.1.cmp(&right.1)),
                LayoutSort::Value => items.sort_by_key(|(_, name)| self.layout_item_value(name)),
                LayoutSort::Source => items.sort_by_key(|(_, name)| self.layout_item_source(name)),
                LayoutSort::Status => items.sort_by_key(|(_, name)| self.layout_item_status(name)),
            }
            rows.extend(items.into_iter().map(|(item_index, name)| LayoutRow::Item {
                group_index,
                item_index,
                name,
            }));
        }
        rows
    }

    fn restore_layout_selection(&mut self) {
        let rows = self.layout_rows();
        let selected = self
            .layout_selection
            .as_ref()
            .and_then(|anchor| rows.iter().position(|row| row.anchor() == *anchor));
        if let Some(index) = selected {
            self.saved_selection = index;
        } else {
            self.saved_selection = self.saved_selection.min(rows.len().saturating_sub(1));
        }
        ensure_index_visible(
            self.saved_selection,
            self.saved_capacity,
            &mut self.saved_top,
        );
    }

    fn remember_visible_layout_selection(&mut self) {
        if self.saved_view != SavedView::Layout {
            return;
        }
        if let Some(row) = self.layout_rows().get(self.saved_selection) {
            self.layout_selection = Some(row.anchor());
        }
    }

    fn group_containing_item(&self, item: &str) -> Option<(usize, String)> {
        self.manifest
            .layout
            .groups
            .iter()
            .enumerate()
            .find(|(_, group)| group.items.iter().any(|candidate| candidate == item))
            .map(|(index, group)| (index, group.name.clone()))
    }

    fn layout_item_value(&self, name: &str) -> Option<u64> {
        self.manifest
            .reflection
            .iter()
            .position(|entry| entry.name == name)
            .and_then(|index| self.resolutions.get(index))
            .and_then(|resolution| resolution.current_offset)
    }

    fn layout_item_source(&self, name: &str) -> String {
        if matches!(name, "DecryptNameIndex" | "DecryptNameNumber") {
            if !self.capabilities.publish_bootstrap_outputs {
                return "DISABLED: requires Current-Invocation Semantic Authority / Bootstrap Semantic Discovery"
                    .into();
            }
            return "Bootstrap semantic discovery: UObjectLayout".into();
        }
        if let Some(entry) = self
            .manifest
            .reflection
            .iter()
            .find(|entry| entry.name == name)
        {
            return match &entry.selector {
                ReflectionSelector::ExactPath { path } => format!(
                    "{}: {}",
                    if self
                        .index
                        .authority_model
                        .reviewed_build_binding()
                        .is_some()
                    {
                        "Reviewed build-pinned SDK authority"
                    } else {
                        "GObjects reflection"
                    },
                    path.iter()
                        .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
                        .collect::<Vec<_>>()
                        .join(" -> ")
                ),
                ReflectionSelector::SemanticAlias { selector } => format!(
                    "GObjects reflection: semantic {}::{} via {:?}",
                    selector.owner.package, selector.owner.owner, selector.runtime_validator
                ),
            };
        }
        if name.ends_with("_RECIPE") || matches!(name, "ACTOR_CONTAINER" | "ACTORS_ARRAY") {
            if self.capabilities.publish_runtime_outputs {
                "Runtime semantic discovery: selected target recipe".into()
            } else {
                "DISABLED: requires Current-Invocation Semantic Authority / Runtime Semantic Discovery"
                    .into()
            }
        } else if self.capabilities.publish_runtime_outputs {
            "GObjects reflection: canonical selected-target declaration".into()
        } else {
            "DISABLED: selected-target aliases require Current-Invocation Semantic Authority".into()
        }
    }

    fn layout_item_status(&self, name: &str) -> String {
        if let Some(index) = self
            .manifest
            .reflection
            .iter()
            .position(|entry| entry.name == name)
        {
            return self.resolutions.get(index).map_or_else(
                || "missing".into(),
                |resolution| resolution.status.to_string(),
            );
        }
        if matches!(name, "DecryptNameIndex" | "DecryptNameNumber") {
            if !self.capabilities.publish_bootstrap_outputs {
                return "unsupported".into();
            }
            return self
                .index
                .bootstrap_discoveries
                .iter()
                .find(|record| {
                    record.id() == crate::sdk_snapshot::BootstrapDiscoveryId::UObjectLayout
                })
                .map_or_else(|| "missing".into(), |record| record.status_name().into());
        }
        if self.capabilities.publish_runtime_outputs {
            "planned".into()
        } else {
            "unsupported".into()
        }
    }

    fn saved_item_count(&self) -> usize {
        match self.saved_view {
            SavedView::Layout => self.layout_rows().len(),
            SavedView::Targets => RuntimeDiscoveryTargetId::ALL.len() + 1,
            SavedView::Evidence => self.evidence_lines().len(),
        }
    }

    pub fn request_quit(&mut self) {
        if self.dirty && !self.quit_confirmation {
            self.quit_confirmation = true;
            self.message = "unsaved edits: press q again to quit without saving".into();
        } else {
            self.should_quit = true;
        }
    }

    fn selected_saved_index(&self) -> Option<usize> {
        let LayoutRow::Item { name, .. } = self.layout_rows().get(self.saved_selection)?.clone()
        else {
            return None;
        };
        self.manifest
            .reflection
            .iter()
            .position(|entry| entry.name == name)
    }

    fn selected_target(&self) -> Option<RuntimeDiscoveryTargetId> {
        (self.saved_view == SavedView::Targets).then(|| {
            RuntimeDiscoveryTargetId::ALL
                .get(self.saved_selection)
                .copied()
        })?
    }

    fn selected_compatibility(&self) -> bool {
        self.saved_view == SavedView::Targets
            && self.saved_selection == RuntimeDiscoveryTargetId::ALL.len()
    }

    fn selected_layout_row(&self) -> Option<LayoutRow> {
        if self.saved_view != SavedView::Layout {
            return None;
        }
        let rows = self.layout_rows();
        self.layout_selection
            .as_ref()
            .and_then(|anchor| rows.iter().find(|row| row.anchor() == *anchor).cloned())
            .or_else(|| rows.get(self.saved_selection).cloned())
    }

    fn toggle_selected_layout_group(&mut self) {
        let Some(LayoutRow::Group { name, .. }) = self.selected_layout_row() else {
            return;
        };
        if !self.collapsed_layout_groups.remove(&name) {
            self.collapsed_layout_groups.insert(name);
        }
        self.saved_selection = self
            .saved_selection
            .min(self.saved_item_count().saturating_sub(1));
        self.remember_visible_layout_selection();
    }

    fn begin_group_picker(&mut self) -> anyhow::Result<()> {
        let Some(LayoutRow::Item { name, .. }) = self.selected_layout_row() else {
            anyhow::bail!("select a layout item before choosing another Layout Group");
        };
        let (_, current_group) = self
            .group_containing_item(&name)
            .with_context(|| format!("Selected Offset Layout does not contain item '{name}'"))?;
        let highlighted = self
            .manifest
            .layout
            .groups
            .iter()
            .position(|group| group.name == current_group)
            .unwrap_or(0);
        self.input_mode = InputMode::GroupPicker(GroupPickerState {
            item: name,
            current_group,
            filter: String::new(),
            highlighted,
        });
        Ok(())
    }

    fn picker_destinations(&self, picker: &GroupPickerState) -> Vec<String> {
        let filter = picker.filter.to_ascii_lowercase();
        self.manifest
            .layout
            .groups
            .iter()
            .filter(|group| group.name.to_ascii_lowercase().contains(&filter))
            .map(|group| group.name.clone())
            .collect()
    }

    fn handle_group_picker_key(&mut self, code: KeyCode) {
        let InputMode::GroupPicker(mut picker) = self.input_mode.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.message = format!("group assignment for {} cancelled", picker.item);
            }
            KeyCode::Backspace => {
                picker.filter.pop();
                picker.highlighted = 0;
                self.input_mode = InputMode::GroupPicker(picker);
            }
            KeyCode::Char(character) => {
                picker.filter.push(character);
                picker.highlighted = 0;
                self.input_mode = InputMode::GroupPicker(picker);
            }
            KeyCode::Up => {
                picker.highlighted = picker.highlighted.saturating_sub(1);
                self.input_mode = InputMode::GroupPicker(picker);
            }
            KeyCode::Down => {
                let count = self.picker_destinations(&picker).len();
                picker.highlighted = picker
                    .highlighted
                    .saturating_add(1)
                    .min(count.saturating_sub(1));
                self.input_mode = InputMode::GroupPicker(picker);
            }
            KeyCode::Home => {
                picker.highlighted = 0;
                self.input_mode = InputMode::GroupPicker(picker);
            }
            KeyCode::End => {
                picker.highlighted = self.picker_destinations(&picker).len().saturating_sub(1);
                self.input_mode = InputMode::GroupPicker(picker);
            }
            KeyCode::Enter => {
                let Some(destination) = self
                    .picker_destinations(&picker)
                    .get(picker.highlighted)
                    .cloned()
                else {
                    self.message = "no Layout Group matches the picker filter".into();
                    self.input_mode = InputMode::GroupPicker(picker);
                    return;
                };
                match self
                    .manifest
                    .layout
                    .assign_to_group(&picker.item, &destination)
                {
                    Ok(false) => {
                        self.message = format!(
                            "{} already belongs to [{destination}]; layout unchanged",
                            picker.item
                        );
                        self.input_mode = InputMode::Normal;
                    }
                    Ok(true) => {
                        self.collapsed_layout_groups.remove(&destination);
                        self.layout_selection =
                            Some(LayoutSelectionAnchor::Item(picker.item.clone()));
                        self.layout_sort = LayoutSort::Layout;
                        self.dirty = true;
                        self.input_mode = InputMode::Normal;
                        self.restore_layout_selection();
                        self.message = format!("moved {} to [{destination}]", picker.item);
                    }
                    Err(error) => {
                        self.message = error.to_string();
                        self.input_mode = InputMode::GroupPicker(picker);
                    }
                }
            }
            _ => self.input_mode = InputMode::GroupPicker(picker),
        }
    }

    fn begin_layout_grab(&mut self) -> anyhow::Result<()> {
        if self.layout_sort != LayoutSort::Layout {
            anyhow::bail!("switch to layout order before grabbing a Layout Group or item");
        }
        let row = self
            .selected_layout_row()
            .context("select a Layout Group or item before grabbing it")?;
        if matches!(&row, LayoutRow::Group { name, .. } if name == UNASSIGNED_GROUP) {
            anyhow::bail!("the reserved Unassigned group cannot be grabbed or moved");
        }
        let anchor = row.anchor();
        self.layout_selection = Some(anchor.clone());
        self.input_mode = InputMode::LayoutGrab(LayoutGrabState {
            original_layout: self.manifest.layout.clone(),
            anchor,
            original_dirty: self.dirty,
        });
        self.message =
            "layout row grabbed; arrows/Home/End move, Enter/Space commits, Escape cancels".into();
        Ok(())
    }

    fn move_grabbed_layout_row(
        &mut self,
        grab: &LayoutGrabState,
        delta: Option<isize>,
        boundary: Option<bool>,
    ) -> anyhow::Result<()> {
        match &grab.anchor {
            LayoutSelectionAnchor::Group(name) => {
                let index = self
                    .manifest
                    .layout
                    .groups
                    .iter()
                    .position(|group| group.name == *name)
                    .with_context(|| format!("Layout Group '{name}' disappeared during grab"))?;
                if let Some(end) = boundary {
                    self.manifest.layout.move_group_to_boundary(index, end)?;
                } else if let Some(delta) = delta {
                    self.manifest.layout.move_group(index, delta)?;
                }
            }
            LayoutSelectionAnchor::Item(item) => {
                let (group_index, _) = self.group_containing_item(item).with_context(|| {
                    format!("Selected Offset Layout item '{item}' disappeared during grab")
                })?;
                let item_index = self.manifest.layout.groups[group_index]
                    .items
                    .iter()
                    .position(|candidate| candidate == item)
                    .expect("group lookup found the grabbed item");
                if let Some(end) = boundary {
                    self.manifest
                        .layout
                        .move_item_to_boundary(group_index, item_index, end)?;
                } else if let Some(delta) = delta {
                    self.manifest
                        .layout
                        .move_item(group_index, item_index, delta)?;
                }
            }
        }
        self.layout_selection = Some(grab.anchor.clone());
        self.restore_layout_selection();
        Ok(())
    }

    fn handle_layout_grab_key(&mut self, code: KeyCode) {
        let InputMode::LayoutGrab(grab) = self.input_mode.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.manifest.layout = grab.original_layout;
                self.dirty = grab.original_dirty;
                self.layout_selection = Some(grab.anchor);
                self.input_mode = InputMode::Normal;
                self.restore_layout_selection();
                self.message = "layout grab cancelled; original order restored".into();
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let changed = self.manifest.layout != grab.original_layout;
                self.dirty = grab.original_dirty || changed;
                let label = match &grab.anchor {
                    LayoutSelectionAnchor::Group(name) => format!("Layout Group [{name}]"),
                    LayoutSelectionAnchor::Item(item) => format!("item {item}"),
                };
                self.layout_selection = Some(grab.anchor);
                self.input_mode = InputMode::Normal;
                self.restore_layout_selection();
                self.message = if changed {
                    format!("committed grab for {label}")
                } else {
                    format!("{label} order unchanged")
                };
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Home | KeyCode::End => {
                let result = match code {
                    KeyCode::Up => self.move_grabbed_layout_row(&grab, Some(-1), None),
                    KeyCode::Down => self.move_grabbed_layout_row(&grab, Some(1), None),
                    KeyCode::Home => self.move_grabbed_layout_row(&grab, None, Some(false)),
                    KeyCode::End => self.move_grabbed_layout_row(&grab, None, Some(true)),
                    _ => unreachable!(),
                };
                if let Err(error) = result {
                    self.message = error.to_string();
                }
                self.input_mode = InputMode::LayoutGrab(grab);
            }
            _ => self.input_mode = InputMode::LayoutGrab(grab),
        }
    }

    fn delete_selected_group(&mut self) -> anyhow::Result<()> {
        let Some(LayoutRow::Group { group_index, name }) = self.selected_layout_row() else {
            anyhow::bail!("select an empty layout group before deleting it");
        };
        self.manifest.layout.remove_group(group_index)?;
        self.collapsed_layout_groups.remove(&name);
        self.dirty = true;
        self.layout_selection = self
            .manifest
            .layout
            .groups
            .get(group_index.min(self.manifest.layout.groups.len().saturating_sub(1)))
            .map(|group| LayoutSelectionAnchor::Group(group.name.clone()));
        self.saved_selection = self
            .saved_selection
            .min(self.saved_item_count().saturating_sub(1));
        self.restore_layout_selection();
        Ok(())
    }

    fn cycle_browser_sort(&mut self) {
        self.browser_sort = match self.browser_sort {
            BrowserSort::Declaration => BrowserSort::Name,
            BrowserSort::Name => BrowserSort::Offset,
            BrowserSort::Offset => BrowserSort::Type,
            BrowserSort::Type => BrowserSort::Declaration,
        };
        self.rebuild_browser();
        self.message = format!("SDK tree sort: {:?}", self.browser_sort);
    }

    fn cycle_layout_sort(&mut self) {
        self.remember_visible_layout_selection();
        self.layout_sort = match self.layout_sort {
            LayoutSort::Layout => LayoutSort::Name,
            LayoutSort::Name => LayoutSort::Value,
            LayoutSort::Value => LayoutSort::Source,
            LayoutSort::Source => LayoutSort::Status,
            LayoutSort::Status => LayoutSort::Layout,
        };
        self.restore_layout_selection();
        self.message = format!("layout preview sort: {:?}", self.layout_sort);
    }

    fn apply_layout_sort(&mut self) -> anyhow::Result<()> {
        if self.layout_sort == LayoutSort::Layout {
            anyhow::bail!("choose a preview sort before applying it");
        }
        let group_index = match self.selected_layout_row() {
            Some(LayoutRow::Group { group_index, .. })
            | Some(LayoutRow::Item { group_index, .. }) => group_index,
            None => anyhow::bail!("select a layout group before applying the preview sort"),
        };
        let mut ordered = self.manifest.layout.groups[group_index].items.clone();
        match self.layout_sort {
            LayoutSort::Layout => unreachable!("layout sort was rejected above"),
            LayoutSort::Name => ordered.sort(),
            LayoutSort::Value => ordered.sort_by_key(|name| self.layout_item_value(name)),
            LayoutSort::Source => ordered.sort_by_key(|name| self.layout_item_source(name)),
            LayoutSort::Status => ordered.sort_by_key(|name| self.layout_item_status(name)),
        }
        let group_name = self.manifest.layout.groups[group_index].name.clone();
        let changed = self
            .manifest
            .layout
            .apply_group_item_order(&group_name, ordered)?;
        self.layout_sort = LayoutSort::Layout;
        self.dirty |= changed;
        self.restore_layout_selection();
        Ok(())
    }

    fn cycle_saved_view(&mut self) {
        self.remember_visible_layout_selection();
        self.saved_view = match self.saved_view {
            SavedView::Layout => SavedView::Targets,
            SavedView::Targets => SavedView::Evidence,
            SavedView::Evidence => SavedView::Layout,
        };
        self.saved_selection = 0;
        self.saved_top = 0;
        self.message = format!("right view: {:?}", self.saved_view);
    }

    fn begin_group_name_input(&mut self, rename: bool) {
        if rename {
            if let Some(LayoutRow::Group { group_index, name }) = self.selected_layout_row() {
                if name == UNASSIGNED_GROUP {
                    self.message = "the reserved Unassigned group cannot be renamed".into();
                } else {
                    self.input_mode = InputMode::GroupName {
                        buffer: name,
                        rename: Some(group_index),
                    };
                }
            } else {
                self.message = "select a layout group before renaming it".into();
            }
        } else {
            self.input_mode = InputMode::GroupName {
                buffer: String::new(),
                rename: None,
            };
        }
    }

    fn finish_group_name_input(
        &mut self,
        name: String,
        rename: Option<usize>,
    ) -> anyhow::Result<()> {
        match rename {
            Some(index) => {
                let old = self.manifest.layout.groups[index].name.clone();
                self.manifest.layout.rename_group(index, name.clone())?;
                if self.collapsed_layout_groups.remove(&old) {
                    self.collapsed_layout_groups.insert(name.clone());
                }
                if self.layout_selection == Some(LayoutSelectionAnchor::Group(old.clone())) {
                    self.layout_selection = Some(LayoutSelectionAnchor::Group(name.clone()));
                }
                self.message = format!("renamed [{old}] to [{name}]");
            }
            None => {
                self.manifest.layout.add_group(name.clone())?;
                self.message = format!("created [{name}]");
            }
        }
        self.dirty = true;
        self.restore_layout_selection();
        Ok(())
    }

    fn move_active_selection(&mut self, delta: isize) {
        match self.active_pane {
            Pane::Browser => {
                self.browser_selection = self
                    .browser_selection
                    .saturating_add_signed(delta)
                    .min(self.filtered_rows.len().saturating_sub(1));
            }
            Pane::Saved => {
                self.saved_selection = self
                    .saved_selection
                    .saturating_add_signed(delta)
                    .min(self.saved_item_count().saturating_sub(1));
            }
            Pane::Details => {
                self.details_scroll = if delta.is_negative() {
                    self.details_scroll
                        .saturating_sub(delta.unsigned_abs().min(u16::MAX as usize) as u16)
                } else {
                    self.details_scroll
                        .saturating_add(delta.min(u16::MAX as isize) as u16)
                }
                .min(self.max_details_scroll());
            }
        }
        self.remember_visible_layout_selection();
        self.ensure_active_visible();
    }

    fn page_active_selection(&mut self, direction: isize) {
        let amount = match self.active_pane {
            Pane::Browser => self.browser_capacity,
            Pane::Saved => self.saved_capacity,
            Pane::Details => self.details_capacity,
        }
        .max(1) as isize;
        self.move_active_selection(direction.saturating_mul(amount));
    }

    fn active_selection_boundary(&mut self, end: bool) {
        match self.active_pane {
            Pane::Browser => {
                self.browser_selection = if end {
                    self.filtered_rows.len().saturating_sub(1)
                } else {
                    0
                };
            }
            Pane::Saved => {
                self.saved_selection = if end {
                    self.saved_item_count().saturating_sub(1)
                } else {
                    0
                };
            }
            Pane::Details => self.details_scroll = if end { self.max_details_scroll() } else { 0 },
        }
        self.remember_visible_layout_selection();
        self.ensure_active_visible();
    }

    fn ensure_active_visible(&mut self) {
        match self.active_pane {
            Pane::Browser => ensure_index_visible(
                self.browser_selection,
                self.browser_capacity,
                &mut self.browser_top,
            ),
            Pane::Saved => ensure_index_visible(
                self.saved_selection,
                self.saved_capacity,
                &mut self.saved_top,
            ),
            Pane::Details => {
                self.details_scroll = self.details_scroll.min(self.max_details_scroll());
            }
        }
    }

    fn ensure_visible(&mut self) {
        ensure_index_visible(
            self.browser_selection,
            self.browser_capacity,
            &mut self.browser_top,
        );
        ensure_index_visible(
            self.saved_selection,
            self.saved_capacity,
            &mut self.saved_top,
        );
        self.details_scroll = self.details_scroll.min(self.max_details_scroll());
    }

    fn max_details_scroll(&self) -> u16 {
        let width = self.details_area.width.saturating_sub(2).max(1) as usize;
        self.details_lines()
            .iter()
            .map(|line| line.chars().count().max(1).div_ceil(width))
            .sum::<usize>()
            .saturating_sub(self.details_capacity)
            .min(u16::MAX as usize) as u16
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        let pane = if rect_contains(self.browser_area, mouse.column, mouse.row) {
            Some(Pane::Browser)
        } else if rect_contains(self.saved_area, mouse.column, mouse.row) {
            Some(Pane::Saved)
        } else if rect_contains(self.details_area, mouse.column, mouse.row) {
            Some(Pane::Details)
        } else {
            None
        };
        let Some(pane) = pane else { return };
        match mouse.kind {
            MouseEventKind::Down(_) => {
                self.active_pane = pane;
                let area = match pane {
                    Pane::Browser => self.browser_area,
                    Pane::Saved => self.saved_area,
                    Pane::Details => self.details_area,
                };
                let row = mouse.row.saturating_sub(area.y.saturating_add(1)) as usize;
                match pane {
                    Pane::Browser => {
                        self.browser_selection = (self.browser_top + row)
                            .min(self.filtered_rows.len().saturating_sub(1));
                    }
                    Pane::Saved => {
                        self.saved_selection =
                            (self.saved_top + row).min(self.saved_item_count().saturating_sub(1));
                        self.remember_visible_layout_selection();
                    }
                    Pane::Details => {}
                }
            }
            MouseEventKind::ScrollUp => {
                self.active_pane = pane;
                self.move_active_selection(-3);
            }
            MouseEventKind::ScrollDown => {
                self.active_pane = pane;
                self.move_active_selection(3);
            }
            _ => {}
        }
    }

    fn details_lines(&self) -> Vec<String> {
        match self.active_pane {
            Pane::Browser => self.browser_details_lines(),
            Pane::Saved | Pane::Details => self.saved_details_lines(),
        }
    }

    fn browser_details_lines(&self) -> Vec<String> {
        let Some(row_index) = self.filtered_rows.get(self.browser_selection) else {
            return vec!["No SDK declaration selected.".into()];
        };
        let Some(row) = self.browser_rows.get(*row_index) else {
            return vec!["No SDK declaration selected.".into()];
        };
        match &row.node {
            BrowserNode::Package(package) => vec![
                format!("Package: {package}"),
                "Source: detached SDK snapshot package hierarchy".into(),
                "Enter toggles this package.".into(),
            ],
            BrowserNode::Aggregate { identity, cpp_name } => vec![
                format!("Declaration: {cpp_name}"),
                format!(
                    "Identity: {:?} {}::{}",
                    identity.owner_kind, identity.package, identity.owner
                ),
                "Source: detached SDK snapshot aggregate hierarchy".into(),
                "Enter toggles exact relationship facts and declaration sections.".into(),
            ],
            BrowserNode::Metaclass { owner, name } => vec![
                format!("Reflection metaclass: {name}"),
                format!("Aggregate: {owner}"),
                "This is a captured aggregate fact; it is separate from extends and implements."
                    .into(),
            ],
            BrowserNode::Relationship(relationship) => {
                let mut lines = vec![
                    format!("SDK Declaration Relationship: {}", relationship.kind),
                    format!("Source: {}", relationship.source),
                    format!("Status: {}", relationship.outcome.status_name()),
                ];
                if let Some(target) = relationship.outcome.resolved_target() {
                    lines.push(format!("Exact target: {target}"));
                    lines.push("Enter navigates to this exact declaration identity.".into());
                }
                if let Some(diagnostic) = relationship.outcome.diagnostic() {
                    lines.push(format!("Diagnostic: {diagnostic}"));
                }
                match &relationship.outcome {
                    SdkDeclarationRelationshipOutcome::Ambiguous { candidates, .. } => {
                        lines.extend(
                            candidates
                                .iter()
                                .map(|candidate| format!("Candidate (not selected): {candidate}")),
                        );
                    }
                    SdkDeclarationRelationshipOutcome::Cyclic { chain, .. } => {
                        lines.push(format!(
                            "Cycle: {}",
                            chain
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join(" -> ")
                        ));
                    }
                    _ => {}
                }
                lines
            }
            BrowserNode::DeclarationSection {
                owner,
                inheritance_distance,
                ancestor_chain,
                ..
            } => vec![
                if *inheritance_distance == 0 {
                    "Declaration section: Declared here".into()
                } else {
                    format!("Declaration section: Inherited from {owner}")
                },
                format!("Exact declaring owner: {owner}"),
                format!("Inheritance distance: {inheritance_distance}"),
                format!(
                    "Ancestor chain: {}",
                    ancestor_chain
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" -> ")
                ),
                "Enter collapses or expands this declaration section.".into(),
            ],
            BrowserNode::Property(property) => vec![
                format!("Property: {}", property.display_name),
                format!("Raw reflected spelling: {}", property.selector.property),
                format!(
                    "Exact declaration identity: {} {}::{}::{}",
                    property.selector.owner_kind,
                    property.selector.package,
                    property.selector.owner,
                    property.selector.property
                ),
                format!(
                    "Owner: {} {}::{}",
                    property.selector.owner_kind,
                    property.selector.package,
                    property.selector.owner
                ),
                format!("C++ type: {}", property.cpp_type),
                format!("Offset: 0x{:X}", property.offset),
                format!("Size: 0x{:X}", property.size),
                format!("Boundary: {:?}", property.boundary),
                format!("Inherited Declaration: {}", property.inherited),
                format!("Inheritance distance: {}", property.inheritance_distance),
                format!(
                    "Ancestor chain: {}",
                    property
                        .ancestor_chain
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" -> ")
                ),
                format!(
                    "Offset source: {}",
                    if self
                        .index
                        .authority_model
                        .reviewed_build_binding()
                        .is_some()
                    {
                        "Reviewed Build-Pinned SDK Authority"
                    } else {
                        "GObjects reflection in the detached SDK snapshot"
                    }
                ),
                property
                    .boundary
                    .composition_block_reason()
                    .unwrap_or("Enter traverses this inline aggregate.")
                    .into(),
            ],
            BrowserNode::Function {
                owner,
                function,
                display_name,
                inheritance_distance,
                ancestor_chain,
                override_relationship,
            } => {
                let mut lines = vec![
                    format!("Function: {display_name}"),
                    format!("Raw reflected spelling: {}", function.name),
                    format!("Exact declaring owner: {owner}"),
                    format!("Flags: 0x{:X}", function.flags),
                    format!("Parameters: {}", function.params.len()),
                    format!("Inheritance distance: {inheritance_distance}"),
                    format!(
                        "Ancestor chain: {}",
                        ancestor_chain
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(" -> ")
                    ),
                    format!(
                        "Override evidence: {}",
                        override_relationship.outcome.status_name()
                    ),
                ];
                if let Some(target) = override_relationship.outcome.resolved_target() {
                    lines.push(format!("overrides {target}"));
                }
                if let Some(diagnostic) = override_relationship.outcome.diagnostic() {
                    lines.push(format!("Override diagnostic: {diagnostic}"));
                }
                lines
            }
        }
    }

    fn saved_details_lines(&self) -> Vec<String> {
        match self.saved_view {
            SavedView::Layout => match self.selected_layout_row() {
                Some(LayoutRow::Group { group_index, name }) => vec![
                    format!("Output group: [{name}]"),
                    format!(
                        "Items: {}",
                        self.manifest.layout.groups[group_index].items.len()
                    ),
                    if name == UNASSIGNED_GROUP {
                        "Status: generation is blocked until this group is empty.".into()
                    } else {
                        "Status: persisted publication group.".into()
                    },
                    "Enter collapses/expands; Space grabs; n creates; e renames; d deletes an empty group."
                        .into(),
                ],
                Some(LayoutRow::Item { name, .. }) => vec![
                    format!("Output item: {name}"),
                    format!(
                        "Value: {}",
                        self.layout_item_value(&name).map_or_else(
                            || "resolved during publication".into(),
                            |value| format!("0x{value:X}")
                        )
                    ),
                    format!("Status: {}", self.layout_item_status(&name)),
                    format!("Offset source: {}", self.layout_item_source(&name)),
                    "m opens the destination picker; Space grabs the item for in-group ordering."
                        .into(),
                ],
                None => vec!["No output-layout row selected.".into()],
            },
            SavedView::Targets => self
                .target_lines()
                .into_iter()
                .chain(std::iter::once(format!(
                    "[{}] compatibility LOCAL_PLAYER",
                    if self.manifest.compatibility.local_player_alias {
                        "x"
                    } else {
                        " "
                    }
                )))
                .nth(self.saved_selection)
                .map_or_else(
                    || vec!["No Runtime Discovery target selected.".into()],
                    |line| {
                        vec![
                            line,
                            "Source: user-selected Runtime Discovery request".into(),
                        ]
                    },
                ),
            SavedView::Evidence => self
                .evidence_lines()
                .get(self.saved_selection)
                .cloned()
                .map_or_else(
                    || vec!["No discovery evidence selected.".into()],
                    |line| vec![line],
                ),
        }
    }

    fn handle_key(&mut self, code: KeyCode) {
        if matches!(self.input_mode, InputMode::GroupPicker(_)) {
            self.handle_group_picker_key(code);
            return;
        }
        if matches!(self.input_mode, InputMode::LayoutGrab(_)) {
            self.handle_layout_grab_key(code);
            return;
        }
        match &mut self.input_mode {
            InputMode::Search(buffer) => match code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.search = buffer.clone();
                    self.input_mode = InputMode::Normal;
                    self.rebuild_browser();
                }
                KeyCode::Backspace => {
                    buffer.pop();
                    self.search = buffer.clone();
                    self.rebuild_browser();
                }
                KeyCode::Char(character) => {
                    buffer.push(character);
                    self.search = buffer.clone();
                    self.rebuild_browser();
                }
                _ => {}
            },
            InputMode::Alias { buffer, action } => match code {
                KeyCode::Esc => self.input_mode = InputMode::Normal,
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(character) => buffer.push(character),
                KeyCode::Enter => {
                    let alias = buffer.clone();
                    let action = action.clone();
                    let result = match action {
                        AliasAction::Add(path) => self.add_path_with_alias(path, alias),
                        AliasAction::Rename(index) => self.rename_saved(index, alias),
                    };
                    match result {
                        Ok(()) => self.input_mode = InputMode::Normal,
                        Err(error) => self.message = error.to_string(),
                    }
                }
                _ => {}
            },
            InputMode::GroupName { buffer, rename } => match code {
                KeyCode::Esc => self.input_mode = InputMode::Normal,
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(character) => buffer.push(character),
                KeyCode::Enter => {
                    let name = buffer.clone();
                    let rename = *rename;
                    match self.finish_group_name_input(name, rename) {
                        Ok(()) => self.input_mode = InputMode::Normal,
                        Err(error) => self.message = error.to_string(),
                    }
                }
                _ => {}
            },
            InputMode::Normal => self.handle_normal_key(code),
            InputMode::GroupPicker(_) | InputMode::LayoutGrab(_) => {
                unreachable!("transient layout modes are handled before borrowing input state")
            }
        }
    }

    fn handle_normal_key(&mut self, code: KeyCode) {
        if code != KeyCode::Char('q') {
            self.quit_confirmation = false;
        }
        match code {
            KeyCode::Tab => {
                self.active_pane = match self.active_pane {
                    Pane::Browser => Pane::Saved,
                    Pane::Saved => Pane::Details,
                    Pane::Details => Pane::Browser,
                }
            }
            KeyCode::Up => self.move_active_selection(-1),
            KeyCode::Down => self.move_active_selection(1),
            KeyCode::PageUp => self.page_active_selection(-1),
            KeyCode::PageDown => self.page_active_selection(1),
            KeyCode::Home => self.active_selection_boundary(false),
            KeyCode::End => self.active_selection_boundary(true),
            KeyCode::Char('/') => self.input_mode = InputMode::Search(self.search.clone()),
            KeyCode::Enter => {
                if self.active_pane == Pane::Browser {
                    let result = self.navigate_selected();
                    self.report(result);
                } else if self.active_pane == Pane::Saved && self.saved_view == SavedView::Layout {
                    self.toggle_selected_layout_group();
                }
            }
            KeyCode::Backspace => self.breadcrumb_back(),
            KeyCode::Char('a') => {
                if let Some(path) = self.active_path() {
                    let alias = path
                        .last()
                        .map(|step| suggested_alias(&step.property))
                        .unwrap_or_default();
                    self.input_mode = InputMode::Alias {
                        buffer: alias,
                        action: AliasAction::Add(path),
                    };
                }
            }
            KeyCode::Char('e') => {
                if matches!(self.selected_layout_row(), Some(LayoutRow::Group { .. })) {
                    self.begin_group_name_input(true);
                } else if let Some(index) = self.selected_saved_index() {
                    self.input_mode = InputMode::Alias {
                        buffer: self.manifest.reflection[index].name.clone(),
                        action: AliasAction::Rename(index),
                    };
                }
            }
            KeyCode::Char('r') => {
                if let Some(index) = self.selected_saved_index() {
                    let result = self.retarget_saved_to_selected(index);
                    self.report(result);
                }
            }
            KeyCode::Char('d') => {
                if let Some(index) = self.selected_saved_index() {
                    let result = self.remove_saved(index);
                    self.report(result);
                } else if matches!(self.selected_layout_row(), Some(LayoutRow::Group { .. })) {
                    let result = self.delete_selected_group();
                    self.report(result);
                }
            }
            KeyCode::Char('n') if self.active_pane == Pane::Saved => {
                self.begin_group_name_input(false)
            }
            KeyCode::Char('m')
                if self.active_pane == Pane::Saved && self.saved_view == SavedView::Layout =>
            {
                let result = self.begin_group_picker();
                self.report(result);
            }
            KeyCode::Char(' ')
                if self.active_pane == Pane::Saved && self.saved_view == SavedView::Layout =>
            {
                let result = self.begin_layout_grab();
                self.report(result);
            }
            KeyCode::Char('o') => match self.active_pane {
                Pane::Browser => self.cycle_browser_sort(),
                Pane::Saved | Pane::Details if self.saved_view == SavedView::Layout => {
                    self.cycle_layout_sort()
                }
                Pane::Saved | Pane::Details => {}
            },
            KeyCode::Char('O') if self.saved_view == SavedView::Layout => {
                let result = self.apply_layout_sort();
                self.report(result);
            }
            KeyCode::Char('v') => self.cycle_saved_view(),
            KeyCode::Char('s') => {
                let result = if self.runtime_selection_mode {
                    self.save_and_stop()
                } else {
                    self.save_only()
                };
                self.report(result);
            }
            KeyCode::Char('g') => {
                let result = if self.runtime_selection_mode {
                    self.save_and_continue()
                } else {
                    self.save_generate()
                };
                self.report(result);
            }
            KeyCode::Char('t') => {
                if let Some(target) = self.selected_target() {
                    let result = self.toggle_runtime_target(target);
                    self.report(result);
                } else if self.selected_compatibility() {
                    self.toggle_local_player_compatibility();
                }
            }
            KeyCode::Char('q') => self.request_quit(),
            _ => {}
        }
    }

    fn report(&mut self, result: anyhow::Result<()>) {
        if let Err(error) = result {
            self.message = error.to_string();
        }
    }
}

#[allow(dead_code)]
pub fn run(
    index: SdkSnapshot,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    output_path: PathBuf,
    migrated_from_schema: Option<u32>,
) -> anyhow::Result<()> {
    run_with_presentation(
        index,
        CanonicalDisplayProjection::raw(),
        manifest,
        manifest_path,
        output_path,
        migrated_from_schema,
    )
}

pub fn run_with_presentation(
    index: SdkSnapshot,
    presentation: CanonicalDisplayProjection,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    output_path: PathBuf,
    migrated_from_schema: Option<u32>,
) -> anyhow::Result<()> {
    let mut terminal = TerminalSession::enter()?;
    let mut state =
        TuiState::new_with_presentation(index, presentation, manifest, manifest_path, output_path);
    state.apply_migration_notice(migrated_from_schema);
    while !state.should_quit {
        terminal.terminal.draw(|frame| draw(frame, &mut state))?;
        match event::read().context("read Offset Generator input")? {
            Event::Key(key) if key.kind == KeyEventKind::Press => state.handle_key(key.code),
            Event::Mouse(mouse) => state.handle_mouse(mouse),
            _ => {}
        }
    }
    Ok(())
}

pub fn run_runtime_selection(
    index: SdkSnapshot,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    migrated_from_schema: Option<u32>,
) -> anyhow::Result<RuntimeSelectionAction> {
    let mut terminal = TerminalSession::enter()?;
    let mut state = TuiState::new_for_runtime_selection(index, manifest, manifest_path);
    state.apply_migration_notice(migrated_from_schema);
    while !state.should_quit {
        terminal.terminal.draw(|frame| draw(frame, &mut state))?;
        match event::read().context("read Runtime Discovery selector input")? {
            Event::Key(key) if key.kind == KeyEventKind::Press => state.handle_key(key.code),
            Event::Mouse(mouse) => state.handle_mouse(mouse),
            _ => {}
        }
    }
    state.exit_action.context(
        "Runtime Discovery selection quit without saving; SDK remains available and no runtime attachment was opened",
    )
}

struct TerminalSession {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalSession {
    fn enter() -> anyhow::Result<Self> {
        enable_raw_mode().context("enable terminal raw mode")?;
        let mut stdout = std::io::stdout();
        if let Err(error) = execute!(stdout, EnterAlternateScreen, EnableMouseCapture) {
            let _ = disable_raw_mode();
            return Err(error).context("enter alternate screen");
        }
        let terminal = Terminal::new(CrosstermBackend::new(stdout))?;
        Ok(Self { terminal })
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(
            self.terminal.backend_mut(),
            DisableMouseCapture,
            LeaveAlternateScreen
        );
        let _ = self.terminal.show_cursor();
    }
}

fn draw(frame: &mut ratatui::Frame<'_>, state: &mut TuiState) {
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(5),
            Constraint::Length(6),
        ])
        .split(frame.area());
    let breadcrumb = if state.breadcrumbs.is_empty() {
        "all SDK declarations".into()
    } else {
        state
            .breadcrumbs
            .iter()
            .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
            .collect::<Vec<_>>()
            .join(" -> ")
    };
    frame.render_widget(
        Paragraph::new(format!(
            "Authority: {}\nSearch: {}  Path: {}  accumulated: 0x{:X}  SDK sort: {:?}",
            state.index.authority_model.label(),
            state.search,
            breadcrumb,
            state.accumulated_offset,
            state.browser_sort
        ))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("SDK Offset Generator"),
        ),
        areas[0],
    );
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(areas[1]);
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(panes[1]);
    state.browser_area = panes[0];
    state.saved_area = right[0];
    state.details_area = right[1];
    state.browser_capacity = panes[0].height.saturating_sub(2).max(1) as usize;
    state.saved_capacity = right[0].height.saturating_sub(2).max(1) as usize;
    state.details_capacity = right[1].height.saturating_sub(2).max(1) as usize;
    state.ensure_visible();
    draw_browser(frame, panes[0], state);
    draw_saved(frame, right[0], state);
    draw_details(frame, right[1], state);
    let input = match &state.input_mode {
        InputMode::Normal => String::new(),
        InputMode::Search(value) => format!("search> {value}"),
        InputMode::Alias { buffer, .. } => format!("alias> {buffer}"),
        InputMode::GroupName { buffer, .. } => format!("group> {buffer}"),
        InputMode::GroupPicker(picker) => format!("group filter> {}", picker.filter),
        InputMode::LayoutGrab(grab) => match &grab.anchor {
            LayoutSelectionAnchor::Group(name) => format!("GRABBED Layout Group [{name}]"),
            LayoutSelectionAnchor::Item(item) => format!("GRABBED item {item}"),
        },
    };
    frame.render_widget(
        Paragraph::new(format!(
            "Tab panes  arrows/PgUp/PgDn/Home/End scroll  mouse wheel/click  / search  Enter expand/traverse\na add  n group  e rename  d remove  m choose group  Space grab  o preview sort  O apply  v view\nt toggle target/compat  Backspace path up  s save-only  g save+continue/generate  q quit\n{}\n{}",
            input, state.message
        ))
        .wrap(Wrap { trim: true })
        .block(Block::default().borders(Borders::ALL).title("Actions")),
        areas[2],
    );
    if let InputMode::GroupPicker(picker) = &state.input_mode {
        draw_group_picker(frame, picker, state);
    }
}

fn draw_group_picker(frame: &mut ratatui::Frame<'_>, picker: &GroupPickerState, state: &TuiState) {
    let area = centered_rect(64, 58, frame.area());
    frame.render_widget(Clear, area);
    let destinations = state.picker_destinations(picker);
    let capacity = area.height.saturating_sub(2).max(1) as usize;
    let start = picker
        .highlighted
        .saturating_add(1)
        .saturating_sub(capacity);
    let items = destinations
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .map(|(index, group)| {
            let current = if *group == picker.current_group {
                "  [current]"
            } else {
                ""
            };
            let style = if index == picker.highlighted {
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(Span::styled(format!("{group}{current}"), style)))
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(format!(
                    "Move {} to Layout Group · filter: {} · Enter commit · Esc cancel",
                    picker.item, picker.filter
                )),
        ),
        area,
    );
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

fn draw_browser(frame: &mut ratatui::Frame<'_>, area: Rect, state: &TuiState) {
    let capacity = area.height.saturating_sub(2) as usize;
    let start = state.browser_top;
    let items = state
        .filtered_rows
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .filter_map(|(visible_index, row_index)| {
            let row = state.browser_rows.get(*row_index)?;
            let mut style = Style::default();
            if visible_index == state.browser_selection {
                style = style.bg(Color::Blue).add_modifier(Modifier::BOLD);
            }
            let indent = "  ".repeat(row.depth as usize);
            let text = match &row.node {
                BrowserNode::Package(package) => {
                    let expanded = !state.search.is_empty()
                        || state.current_owner.is_some()
                        || state.expanded_packages.contains(package);
                    format!(
                        "{indent}{} package {package}",
                        if expanded { "▾" } else { "▸" }
                    )
                }
                BrowserNode::Aggregate { identity, cpp_name } => {
                    let expanded = !state.search.is_empty()
                        || state.current_owner.is_some()
                        || state.expanded_aggregates.contains(identity);
                    format!(
                        "{indent}{} {} {cpp_name}",
                        if expanded { "▾" } else { "▸" },
                        identity.owner_kind
                    )
                }
                BrowserNode::Metaclass { name, .. } => {
                    format!("{indent}• reflection metaclass: {name}")
                }
                BrowserNode::Relationship(relationship) => {
                    let outcome = match &relationship.outcome {
                        SdkDeclarationRelationshipOutcome::Resolved { target } => {
                            format!("{target}")
                        }
                        SdkDeclarationRelationshipOutcome::Absent => "<none>".into(),
                        SdkDeclarationRelationshipOutcome::Missing { .. } => {
                            "<missing evidence>".into()
                        }
                        SdkDeclarationRelationshipOutcome::Ambiguous { candidates, .. } => {
                            format!("<ambiguous: {} candidates>", candidates.len())
                        }
                        SdkDeclarationRelationshipOutcome::Unsupported { .. } => {
                            "<unsupported>".into()
                        }
                        SdkDeclarationRelationshipOutcome::Cyclic { .. } => "<cyclic>".into(),
                    };
                    format!("{indent}↳ {}: {outcome}", relationship.kind)
                }
                BrowserNode::DeclarationSection {
                    browsed,
                    owner,
                    inheritance_distance,
                    ..
                } => {
                    let key = DeclarationSectionKey {
                        browsed: browsed.clone(),
                        owner: owner.clone(),
                    };
                    let expanded = !state.search.is_empty()
                        || !state.collapsed_declaration_sections.contains(&key);
                    let label = if *inheritance_distance == 0 {
                        "Declared here".into()
                    } else {
                        format!("Inherited from {owner}")
                    };
                    format!("{indent}{} {label}", if expanded { "▾" } else { "▸" })
                }
                BrowserNode::Property(property) => format!(
                    "{indent}• property {} : {}  +0x{:X}  size 0x{:X}  {:?}",
                    property.display_name,
                    property.cpp_type,
                    property.offset,
                    property.size,
                    property.boundary
                ),
                BrowserNode::Function {
                    function: _,
                    display_name,
                    override_relationship,
                    ..
                } => {
                    let override_label = match override_relationship.outcome.resolved_target() {
                        Some(target) => format!("  overrides {target}"),
                        None => String::new(),
                    };
                    format!("{indent}• function {display_name}{override_label}")
                }
            };
            Some(ListItem::new(Line::from(Span::styled(text, style))))
        })
        .collect::<Vec<_>>();
    let border = if state.active_pane == Pane::Browser {
        Color::Yellow
    } else {
        Color::DarkGray
    };
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border))
                .title(format!("SDK declaration tree · {:?}", state.browser_sort)),
        ),
        area,
    );
}

fn draw_saved(frame: &mut ratatui::Frame<'_>, area: Rect, state: &TuiState) {
    let capacity = area.height.saturating_sub(2) as usize;
    let start = state.saved_top;
    let lines = match state.saved_view {
        SavedView::Layout => state
            .layout_rows()
            .into_iter()
            .map(|row| match row {
                LayoutRow::Group { group_index, name } => {
                    let expanded = !state.collapsed_layout_groups.contains(&name);
                    let count = state.manifest.layout.groups[group_index].items.len();
                    let blocked = name == UNASSIGNED_GROUP && count > 0;
                    (
                        format!(
                            "{} [{name}] ({count}){}",
                            if expanded { "▾" } else { "▸" },
                            if blocked { "  GENERATION BLOCKED" } else { "" }
                        ),
                        if blocked { Color::Red } else { Color::Cyan },
                    )
                }
                LayoutRow::Item { name, .. } => {
                    let value = state
                        .layout_item_value(&name)
                        .map_or_else(|| "function/recipe".into(), |value| format!("0x{value:X}"));
                    (
                        format!(
                            "  {name} | {value} | {} | {}",
                            state.layout_item_status(&name),
                            state.layout_item_source(&name)
                        ),
                        Color::White,
                    )
                }
            })
            .collect::<Vec<_>>(),
        SavedView::Targets => state
            .target_lines()
            .into_iter()
            .chain(std::iter::once(format!(
                "[{}] compatibility LOCAL_PLAYER (deprecated alias of LOCAL_PLAYERS)",
                if state.manifest.compatibility.local_player_alias {
                    "x"
                } else {
                    " "
                }
            )))
            .map(|line| (line, Color::White))
            .collect(),
        SavedView::Evidence => state
            .evidence_lines()
            .into_iter()
            .map(|line| (line, Color::DarkGray))
            .collect(),
    };
    let items = lines
        .into_iter()
        .enumerate()
        .map(|(index, (line, color))| {
            let style = if index == state.saved_selection {
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(color)
            };
            ListItem::new(Line::from(Span::styled(line, style)))
        })
        .skip(start)
        .take(capacity)
        .collect::<Vec<_>>();
    let border = if state.active_pane == Pane::Saved {
        Color::Yellow
    } else {
        Color::DarkGray
    };
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border))
                .title(format!(
                    "Offset catalog · {:?} · {:?}",
                    state.saved_view, state.layout_sort
                )),
        ),
        area,
    );
}

fn draw_details(frame: &mut ratatui::Frame<'_>, area: Rect, state: &TuiState) {
    let border = if state.active_pane == Pane::Details {
        Color::Yellow
    } else {
        Color::DarkGray
    };
    frame.render_widget(
        Paragraph::new(state.details_lines().join("\n"))
            .scroll((state.details_scroll, 0))
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(border))
                    .title("Details · value, status, and offset source"),
            ),
        area,
    );
}

fn sort_browser_declarations(rows: &mut [BrowserNode], sort: BrowserSort) {
    match sort {
        BrowserSort::Declaration => {}
        BrowserSort::Name => rows.sort_by(|left, right| {
            browser_declaration_name(left).cmp(browser_declaration_name(right))
        }),
        BrowserSort::Offset => rows.sort_by(|left, right| {
            (
                browser_declaration_offset(left),
                browser_declaration_name(left),
            )
                .cmp(&(
                    browser_declaration_offset(right),
                    browser_declaration_name(right),
                ))
        }),
        BrowserSort::Type => rows.sort_by(|left, right| {
            (
                browser_declaration_type(left),
                browser_declaration_name(left),
            )
                .cmp(&(
                    browser_declaration_type(right),
                    browser_declaration_name(right),
                ))
        }),
    }
}

fn browser_declaration_name(row: &BrowserNode) -> &str {
    match row {
        BrowserNode::Property(property) => property.display_name.as_str(),
        BrowserNode::Function { display_name, .. } => display_name.as_str(),
        _ => "",
    }
}

fn browser_declaration_offset(row: &BrowserNode) -> u32 {
    match row {
        BrowserNode::Property(property) => property.offset,
        _ => u32::MAX,
    }
}

fn browser_declaration_type(row: &BrowserNode) -> &str {
    match row {
        BrowserNode::Property(property) => property.cpp_type.as_str(),
        BrowserNode::Function { .. } => "function",
        _ => "",
    }
}

fn browser_aggregate_matches(
    identity: &AggregateIdentity,
    cpp_name: &str,
    metaclass: &str,
    children: &[BrowserTreeRow],
    query: &str,
) -> bool {
    if query.is_empty() {
        return true;
    }
    let mut searchable = format!(
        "{} package:{} {} owner:{} {cpp_name} metaclass:{metaclass}",
        identity.package, identity.package, identity.owner_kind, identity.owner
    )
    .to_ascii_lowercase();
    for child in children {
        searchable.push(' ');
        searchable.push_str(&browser_node_searchable(&child.node));
    }
    query
        .split_whitespace()
        .all(|token| searchable.contains(&token.to_ascii_lowercase()))
}

fn browser_node_searchable(node: &BrowserNode) -> String {
    match node {
        BrowserNode::Package(package) => format!("package:{package} {package}"),
        BrowserNode::Aggregate { identity, cpp_name } => {
            format!(
                "package:{} owner:{} {identity} {cpp_name}",
                identity.package, identity.owner
            )
        }
        BrowserNode::Metaclass { owner, name } => {
            format!("metaclass:{name} {name} {owner}")
        }
        BrowserNode::Relationship(relationship) => {
            let mut value = format!(
                "relationship:{} {} status:{} {}",
                relationship.kind,
                relationship.kind,
                relationship.outcome.status_name(),
                relationship.source
            );
            if let Some(target) = relationship.outcome.resolved_target() {
                value.push_str(&format!(" target:{target} {target}"));
            }
            if let Some(diagnostic) = relationship.outcome.diagnostic() {
                value.push_str(&format!(" diagnostic:{diagnostic}"));
            }
            value
        }
        BrowserNode::DeclarationSection {
            owner,
            inheritance_distance,
            ancestor_chain,
            ..
        } => format!(
            "ancestor:{owner} inherited distance:{inheritance_distance} chain:{}",
            ancestor_chain
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" -> ")
        ),
        BrowserNode::Property(property) => property.searchable(),
        BrowserNode::Function {
            owner,
            function,
            display_name,
            override_relationship,
            ancestor_chain,
            ..
        } => format!(
            "function:{display_name} canonical:{display_name} raw:{} owner:{owner} flags:0x{:X} {} ancestor:{}",
            function.name,
            function.flags,
            browser_node_searchable(&BrowserNode::Relationship(override_relationship.clone())),
            ancestor_chain
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" -> ")
        ),
    }
    .to_ascii_lowercase()
}

fn ensure_index_visible(index: usize, capacity: usize, top: &mut usize) {
    let capacity = capacity.max(1);
    if index < *top {
        *top = index;
    } else if index >= top.saturating_add(capacity) {
        *top = index.saturating_add(1).saturating_sub(capacity);
    }
}

fn rect_contains(area: Rect, column: u16, row: u16) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{
        AggregateKind, BoundaryKind, NormalizedType, SdkAggregate, SdkAuthorityModel, SdkPackage,
        SdkProperty,
    };
    use std::collections::BTreeMap;

    fn fixture() -> SdkSnapshot {
        let vector = AggregateIdentity {
            package: "Core".into(),
            owner_kind: AggregateKind::Struct,
            owner: "Vector".into(),
        };
        let property = |name: &str, offset, boundary, target| SdkProperty {
            name: name.into(),
            property_class: "FixtureProperty".into(),
            cpp_type: name.into(),
            offset,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType { boundary, target },
        };
        let aggregate = |package: &str, kind, name: &str, properties| SdkAggregate {
            kind,
            metaclass: match kind {
                AggregateKind::Class => "Class",
                AggregateKind::Struct => "ScriptStruct",
            }
            .into(),
            package: package.into(),
            name: name.into(),
            cpp_name: name.into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0x100,
            alignment: 8,
            properties,
            functions: vec![],
        };
        let provenance = crate::sdk_snapshot::test_provenance("v1", 1, 0x2000_0000);
        let (bootstrap_discoveries, runtime_discoveries) =
            crate::sdk_snapshot::test_required_discoveries(
                &provenance,
                0x10CF_1828,
                0x1293_7030,
                0x1266_EF70,
                0x126A_E4A8,
            );
        let mut snapshot = SdkSnapshot {
            schema_version: crate::sdk_snapshot::SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance,
            declaration_relationships: Vec::new(),
            packages: BTreeMap::from([
                (
                    "Engine".into(),
                    SdkPackage {
                        classes: vec![aggregate(
                            "Engine",
                            AggregateKind::Class,
                            "Actor",
                            vec![
                                property(
                                    "Location",
                                    0x20,
                                    BoundaryKind::InlineStruct,
                                    Some(vector.clone()),
                                ),
                                property("Owner", 0x30, BoundaryKind::UObjectReference, None),
                            ],
                        )],
                        ..SdkPackage::default()
                    },
                ),
                (
                    "Core".into(),
                    SdkPackage {
                        structs: vec![aggregate(
                            "Core",
                            AggregateKind::Struct,
                            "Vector",
                            vec![property("X", 8, BoundaryKind::Scalar, None)],
                        )],
                        ..SdkPackage::default()
                    },
                ),
            ]),
            bootstrap_discoveries,
            runtime_discoveries,
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        snapshot.populate_test_declaration_relationships();
        snapshot
    }

    fn state() -> TuiState {
        TuiState::new(
            fixture(),
            SelectionManifest::default(),
            "manifest.toml".into(),
            "offsets.rs".into(),
        )
    }

    #[test]
    fn pinned_tui_uses_canonical_primary_labels_raw_searchable_identity_and_explicit_capabilities()
    {
        let mut index = fixture();
        let binding = crate::pinned_sdk::reviewed_index_authority_binding();
        index.authority_model = SdkAuthorityModel::ReviewedBuildPinned {
            binding: binding.clone(),
        };
        index.provenance.build.game_version = "build-pinned-6A59CC87".into();
        index.provenance.build.module.timestamp = binding.module.timestamp;
        index.provenance.build.module.image_size = binding.module.image_size;
        index.bootstrap_discoveries.clear();
        index.runtime_discoveries.clear();
        index.runtime_request = crate::runtime_selection::RuntimeDiscoveryRequest::empty();
        index.runtime_target_outcomes.clear();
        index.verify().unwrap();
        let actor = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        };
        let presentation = CanonicalDisplayProjection::from_display_symbols([
            (
                CanonicalIdentity::Aggregate {
                    identity: actor.clone(),
                },
                "CanonicalActor".into(),
            ),
            (
                CanonicalIdentity::Property {
                    owner: actor.clone(),
                    raw_name: "Location".into(),
                    offset: 0x20,
                },
                "CanonicalLocation".into(),
            ),
        ]);
        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-tui-capabilities-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut state = TuiState::new_with_presentation(
            index,
            presentation,
            SelectionManifest::default(),
            root.join("manifest.toml"),
            root.join("offsets.rs"),
        );
        assert_eq!(
            state.capabilities,
            SdkCapabilities {
                browse_declarations: true,
                canonical_presentation: true,
                select_reflected_properties: true,
                edit_selected_layout: true,
                save_manifest: true,
                publish_reflected_properties: true,
                publish_bootstrap_outputs: false,
                select_runtime_targets: false,
                publish_runtime_outputs: false,
            }
        );

        state.expanded_packages.insert("Engine".into());
        state.expanded_aggregates.insert(actor);
        state.rebuild_browser();
        let property = state.browser_rows.iter().find_map(|row| match &row.node {
            BrowserNode::Property(property) if property.selector.property == "Location" => {
                Some(property)
            }
            _ => None,
        });
        assert_eq!(property.unwrap().display_name, "CanonicalLocation");
        assert!(state.browser_rows.iter().any(|row| matches!(
            &row.node,
            BrowserNode::Aggregate { identity, cpp_name }
                if identity.owner == "Actor" && cpp_name == "CanonicalActor"
        )));

        state.set_search("canonical:canonicallocation".into());
        assert!(state.filtered_rows.iter().any(|index| matches!(
            &state.browser_rows[*index].node,
            BrowserNode::Property(property) if property.selector.property == "Location"
        )));
        state.set_search("raw:location".into());
        assert!(state.filtered_rows.iter().any(|index| matches!(
            &state.browser_rows[*index].node,
            BrowserNode::Property(property) if property.display_name == "CanonicalLocation"
        )));
        state.set_search(String::new());
        select(&mut state, "Location");
        assert!(rendered(&mut state).contains("CanonicalLocation"));
        assert!(rendered(&mut state).contains("Raw reflected spelling: Location"));
        state
            .add_selected_with_alias("ACTOR_LOCATION".into())
            .unwrap();
        let path = state.manifest.reflection[0].exact_path().unwrap();
        assert_eq!(path[0].owner, "Actor");
        assert_eq!(path[0].property, "Location");

        let before = state.manifest.clone();
        let error = state
            .toggle_runtime_target(RuntimeDiscoveryTargetId::ActorList)
            .unwrap_err()
            .to_string();
        assert!(error.contains("Current-Invocation Semantic Authority"));
        assert_eq!(state.manifest, before);
        assert!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .flat_map(|group| &group.items)
                .any(|item| item == crate::selected_layout::DECRYPT_NAME_INDEX)
        );

        state.manifest.reflection.push(ReflectionSelection {
            name: "LIVE_WORLD".into(),
            selector: ReflectionSelector::SemanticAlias {
                selector: crate::offset_generator::SemanticAliasSelector {
                    owner: AggregateIdentity {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "Actor".into(),
                    },
                    reflected_type: crate::offset_generator::TypePredicate::CppType {
                        exact: "ULevel*".into(),
                    },
                    size: Some(8),
                    required_flags: 0,
                    neighborhood: Vec::new(),
                    runtime_validator: crate::offset_generator::RuntimeInvariantId::WorldOwnership,
                },
            },
        });
        state
            .manifest
            .runtime_targets
            .insert(RuntimeDiscoveryTargetId::ActorList);
        state.manifest.compatibility.local_player_alias = true;
        state.manifest.reconcile_layout().unwrap();
        state.manifest.layout.add_group("Pinned".into()).unwrap();
        state
            .manifest
            .layout
            .assign_to_group("ACTOR_LOCATION", "Pinned")
            .unwrap();
        let before_save = state.manifest.clone();
        state.save_only().unwrap();
        let loaded = crate::offset_generator::load_manifest(&root.join("manifest.toml")).unwrap();
        assert_eq!(loaded, before_save);
        assert!(matches!(
            &loaded.reflection[1].selector,
            ReflectionSelector::SemanticAlias { .. }
        ));
        assert!(
            loaded
                .runtime_targets
                .contains(&RuntimeDiscoveryTargetId::ActorList)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    fn select(state: &mut TuiState, property: &str) {
        let aggregates = state
            .index
            .aggregates()
            .map(|value| value.identity())
            .collect::<Vec<_>>();
        state
            .expanded_packages
            .extend(aggregates.iter().map(|identity| identity.package.clone()));
        state.expanded_aggregates.extend(aggregates);
        state.rebuild_browser();
        state.browser_selection = state
            .filtered_rows
            .iter()
            .position(|index| {
                matches!(
                    &state.browser_rows[*index].node,
                    BrowserNode::Property(row) if row.selector.property == property
                )
            })
            .unwrap();
    }

    #[test]
    fn state_supports_add_retarget_rename_remove_and_inline_breadcrumbs() {
        let mut state = state();
        select(&mut state, "Location");
        state.navigate_selected().unwrap();
        assert_eq!(state.accumulated_offset, 0x20);
        select(&mut state, "X");
        state.add_selected_with_alias("LOCATION_X".into()).unwrap();
        assert_eq!(state.manifest.reflection[0].exact_path().unwrap().len(), 2);
        assert_eq!(state.resolutions[0].current_offset, Some(0x28));
        state.rename_saved(0, "ACTOR_LOCATION_X".into()).unwrap();
        state.breadcrumb_back();
        select(&mut state, "Owner");
        state.retarget_saved_to_selected(0).unwrap();
        assert_eq!(
            state.resolutions[0].status,
            crate::offset_generator::SelectionStatus::New
        );
        state.remove_saved(0).unwrap();
        assert!(state.manifest.reflection.is_empty());
    }

    #[test]
    fn failed_cross_namespace_rename_preserves_the_manifest() {
        let mut state = state();
        state
            .toggle_runtime_target(RuntimeDiscoveryTargetId::ActorList)
            .unwrap();
        select(&mut state, "Location");
        state.add_selected_with_alias("LOCATION".into()).unwrap();
        let before = state.manifest.clone();

        let error = state.rename_saved(0, "CURRENT_LEVEL".into()).unwrap_err();
        assert!(error.to_string().contains("assigned more than once"));
        assert_eq!(state.manifest, before);
    }

    #[test]
    fn duplicate_alias_and_disabled_pointer_navigation_are_visible() {
        let mut state = state();
        select(&mut state, "Location");
        assert!(
            state
                .add_selected_with_alias("not-valid".into())
                .unwrap_err()
                .to_string()
                .contains("alias must match")
        );
        state.add_selected_with_alias("LOCATION".into()).unwrap();
        assert!(
            state
                .add_selected_with_alias("LOCATION".into())
                .unwrap_err()
                .to_string()
                .contains("already saved")
        );
        select(&mut state, "Owner");
        assert!(
            state
                .navigate_selected()
                .unwrap_err()
                .to_string()
                .contains("UObject/class")
        );
    }

    #[test]
    fn incremental_field_filters_and_unsaved_quit_prompt_work() {
        let mut state = state();
        state.set_search("package:engine property:location offset:0x20".into());
        assert!(state.filtered_rows.len() >= 4);
        assert!(state.browser_rows.iter().any(|row| {
            matches!(&row.node, BrowserNode::Property(property) if property.selector.property == "Location")
        }));
        state.dirty = true;
        state.request_quit();
        assert!(state.quit_confirmation);
        assert!(!state.should_quit);
        state.request_quit();
        assert!(state.should_quit);
    }

    #[test]
    fn automatic_discoveries_are_visible_but_not_editable_selections() {
        let mut state = state();
        state.index.runtime_discoveries[0].outcome =
            crate::sdk_snapshot::DiscoveryOutcome::Unsupported {
                diagnostic: "runtime state was unsuitable".into(),
            };
        let lines = state.automatic_lines();
        assert!(lines.iter().any(|line| line.contains("target Actor List")));
        assert!(lines.iter().any(|line| line.contains("bootstrap Decrypt")));
        assert!(lines.iter().any(|line| {
            line.contains("runtime GWorld") && line.contains("status=Unsupported")
        }));
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("[auto/read-only] runtime"))
        );
        assert!(state.manifest.reflection.is_empty());
        state.active_pane = Pane::Saved;
        state.saved_view = SavedView::Evidence;
        let evidence_count = state.evidence_lines().len();
        for _ in 0..evidence_count + 2 {
            state.handle_normal_key(KeyCode::Down);
        }
        assert_eq!(state.saved_selection, evidence_count - 1);
        assert!(state.selected_saved_index().is_none());
    }

    #[test]
    fn runtime_target_selection_expands_read_only_dependencies_and_compatibility() {
        let mut state = state();
        state
            .toggle_runtime_target(RuntimeDiscoveryTargetId::LocalPawn)
            .unwrap();
        let request = state.manifest.runtime_request().unwrap();
        assert!(request.requests(RuntimeDiscoveryTargetId::LocalPawn));
        assert!(request.includes(RuntimeDiscoveryTargetId::PlayerController));
        assert!(
            !state
                .manifest
                .runtime_targets
                .contains(&RuntimeDiscoveryTargetId::PlayerController)
        );
        assert!(state.target_lines().iter().any(|line| {
            line.contains("Local Pawn")
                && line.contains("Player Controller (automatic/read-only)")
                && line.contains("LOCAL_PAWN")
        }));
        state.toggle_local_player_compatibility();
        assert!(state.manifest.compatibility.local_player_alias);
    }

    #[test]
    fn primary_tui_actions_save_the_manifest_and_generate_rust() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("dumper_tui_{}_{}", std::process::id(), nonce));
        let manifest_path = directory.join("offset-selections.toml");
        let output_path = directory.join("offsets.rs");
        let mut state = TuiState::new(
            fixture(),
            SelectionManifest::default(),
            manifest_path.clone(),
            output_path.clone(),
        );
        select(&mut state, "Location");
        state
            .add_selected_with_alias("ACTOR_LOCATION".into())
            .unwrap();
        select(&mut state, "Owner");
        state.add_selected_with_alias("ACTOR_OWNER".into()).unwrap();

        state.handle_key(KeyCode::Char('g'));
        assert!(state.message.contains("move these items out of Unassigned"));
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Group { name, .. } if name == UNASSIGNED_GROUP),
        );
        assert!(rendered(&mut state).contains("GENERATION BLOCKED"));
        assert!(!output_path.exists());

        state.manifest.layout.add_group("Actor".into()).unwrap();
        state.collapsed_layout_groups.insert("Actor".into());
        state.saved_capacity = 1;
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "ACTOR_LOCATION"),
        );
        state.handle_key(KeyCode::Char('m'));
        state.handle_key(KeyCode::Up);
        state.handle_key(KeyCode::Enter);
        assert!(!state.collapsed_layout_groups.contains("Actor"));
        assert!(state.saved_top <= state.saved_selection);
        assert!(state.saved_selection < state.saved_top + state.saved_capacity);

        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "ACTOR_OWNER"),
        );
        state.handle_key(KeyCode::Char('m'));
        state.handle_key(KeyCode::Up);
        state.handle_key(KeyCode::Enter);
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Actor")
                .unwrap()
                .items,
            ["ACTOR_LOCATION", "ACTOR_OWNER"]
        );

        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::Up);
        assert!(rendered(&mut state).contains("GRABBED item ACTOR_OWNER"));
        state.handle_key(KeyCode::Enter);
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Actor")
                .unwrap()
                .items,
            ["ACTOR_OWNER", "ACTOR_LOCATION"]
        );

        let persisted_order = state.manifest.layout.clone();
        state.handle_key(KeyCode::Char('o'));
        assert_eq!(state.manifest.layout, persisted_order);
        assert!(rendered(&mut state).contains("Layout · Name"));
        for _ in 0..4 {
            state.handle_key(KeyCode::Char('o'));
        }
        assert_eq!(state.layout_sort, LayoutSort::Layout);
        assert_eq!(state.manifest.layout, persisted_order);

        state.handle_key(KeyCode::Char('o'));
        state.handle_key(KeyCode::Char('O'));
        assert_eq!(state.layout_sort, LayoutSort::Layout);
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Actor")
                .unwrap()
                .items,
            ["ACTOR_LOCATION", "ACTOR_OWNER"]
        );

        state.handle_key(KeyCode::Char('s'));
        assert!(manifest_path.exists());
        let persisted = crate::offset_generator::load_manifest(&manifest_path).unwrap();
        assert_eq!(persisted.layout, state.manifest.layout);
        state.handle_key(KeyCode::Char('g'));

        let generated = std::fs::read_to_string(&output_path).unwrap();
        assert!(generated.contains("pub const ACTOR_LOCATION: u64 = 0x20;"));
        assert!(generated.contains("pub const ACTOR_OWNER: u64 = 0x30;"));
        assert!(generated.find("// [Actor]").unwrap() < generated.find("ACTOR_LOCATION").unwrap());
        assert!(generated.find("ACTOR_LOCATION").unwrap() < generated.find("ACTOR_OWNER").unwrap());
        assert!(generated.ends_with('\n'));

        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "ACTOR_LOCATION"),
        );
        state.handle_key(KeyCode::Char('m'));
        state.handle_key(KeyCode::End);
        state.handle_key(KeyCode::Enter);
        state.output_path = directory.join("blocked.rs");
        state.handle_key(KeyCode::Char('g'));
        assert!(state.message.contains("move these items out of Unassigned"));
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Group { name, .. } if name == UNASSIGNED_GROUP),
        );
        assert!(rendered(&mut state).contains("GENERATION BLOCKED"));
        assert!(!state.output_path.exists());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn sdk_browser_is_a_collapsible_package_aggregate_property_tree() {
        let mut state = state();
        assert!(state.browser_rows.iter().all(|row| row.depth == 0));
        state.browser_selection = state
            .browser_rows
            .iter()
            .position(|row| matches!(&row.node, BrowserNode::Package(name) if name == "Engine"))
            .unwrap();
        state.navigate_selected().unwrap();
        assert!(state.browser_rows.iter().any(|row| {
            row.depth == 1
                && matches!(&row.node, BrowserNode::Aggregate { identity, .. } if identity.owner == "Actor")
        }));
        state.browser_selection = state
            .browser_rows
            .iter()
            .position(|row| {
                matches!(&row.node, BrowserNode::Aggregate { identity, .. } if identity.owner == "Actor")
            })
            .unwrap();
        state.navigate_selected().unwrap();
        assert!(state.browser_rows.iter().any(|row| {
            row.depth == 3
                && matches!(&row.node, BrowserNode::Property(property) if property.selector.property == "Location")
        }));
    }

    #[test]
    fn sdk_declaration_tree_renders_exact_relationships_and_navigates_by_identity() {
        let mut state = state();
        let function = SdkFunction {
            name: "Tick".into(),
            flags: 0x400,
            params: vec![],
        };
        let class = |package: &str, name: &str, cpp_name: &str, functions| SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: package.into(),
            name: name.into(),
            cpp_name: cpp_name.into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0x40,
            alignment: 8,
            properties: vec![],
            functions,
        };
        let actor = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        };
        let base = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "BaseActor".into(),
        };
        let first = AggregateIdentity {
            package: "First".into(),
            owner_kind: AggregateKind::Class,
            owner: "Duplicate".into(),
        };
        let second = AggregateIdentity {
            package: "Second".into(),
            owner_kind: AggregateKind::Class,
            owner: "Duplicate".into(),
        };
        let actor_aggregate = &mut state.index.packages.get_mut("Engine").unwrap().classes[0];
        actor_aggregate.super_cpp_name = Some("ABaseActor".into());
        actor_aggregate.functions.push(function.clone());
        state
            .index
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(class(
                "Engine",
                "BaseActor",
                "ABaseActor",
                vec![function.clone()],
            ));
        state.index.packages.insert(
            "First".into(),
            SdkPackage {
                classes: vec![class("First", "Duplicate", "UDuplicate", vec![])],
                ..SdkPackage::default()
            },
        );
        state.index.packages.insert(
            "Second".into(),
            SdkPackage {
                classes: vec![class("Second", "Duplicate", "UDuplicate", vec![])],
                ..SdkPackage::default()
            },
        );
        state.index.populate_test_declaration_relationships();
        state.index.replace_relationships(
            &SdkDeclarationIdentity::Aggregate(actor.clone()),
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Extends,
                SdkDeclarationIdentity::Aggregate(actor.clone()),
                SdkDeclarationIdentity::Aggregate(base.clone()),
            )],
        );
        state.index.replace_relationships(
            &SdkDeclarationIdentity::Aggregate(actor.clone()),
            SdkDeclarationRelationshipKind::Implements,
            vec![
                SdkDeclarationRelationship::resolved(
                    SdkDeclarationRelationshipKind::Implements,
                    SdkDeclarationIdentity::Aggregate(actor.clone()),
                    SdkDeclarationIdentity::Aggregate(first.clone()),
                ),
                SdkDeclarationRelationship::resolved(
                    SdkDeclarationRelationshipKind::Implements,
                    SdkDeclarationIdentity::Aggregate(actor.clone()),
                    SdkDeclarationIdentity::Aggregate(second.clone()),
                ),
            ],
        );
        let tick = SdkDeclarationIdentity::Function(SdkFunctionIdentity {
            owner: actor.clone(),
            name: "Tick".into(),
        });
        state.index.replace_relationships(
            &tick,
            SdkDeclarationRelationshipKind::Overrides,
            vec![SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Overrides,
                tick.clone(),
                SdkDeclarationIdentity::Function(SdkFunctionIdentity {
                    owner: base.clone(),
                    name: "Tick".into(),
                }),
            )],
        );
        state.index.verify().unwrap();
        state.expanded_packages.insert("Engine".into());
        state.expanded_aggregates.insert(actor.clone());
        state.rebuild_browser();

        let screen = rendered(&mut state);
        assert!(screen.contains("reflection metaclass: Class"));
        assert!(screen.contains("extends: class Engine::BaseActor"));
        assert!(screen.contains("implements: class First::Duplicate"));
        assert!(screen.contains("Declared here"));
        assert!(screen.contains("Inherited from class Engine::BaseActor"));
        assert!(screen.contains("overrides class Engine::BaseActor::Tick"));

        let before_manifest = state.manifest.clone();
        state.handle_key(KeyCode::Char('o'));
        assert_eq!(state.manifest, before_manifest);
        assert!(!state.dirty);

        state.handle_key(KeyCode::Char('/'));
        for character in "first::duplicate".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        assert!(state.browser_rows.iter().any(|row| {
            matches!(
                &row.node,
                BrowserNode::Relationship(relationship)
                    if relationship.outcome.resolved_target()
                        == Some(&SdkDeclarationIdentity::Aggregate(first.clone()))
            )
        }));
        assert!(state.browser_rows.iter().any(|row| {
            matches!(&row.node, BrowserNode::Aggregate { identity, .. } if *identity == actor)
        }));
        state.set_search(String::new());

        state.browser_selection = state
            .filtered_rows
            .iter()
            .position(|row_index| {
                matches!(
                    &state.browser_rows[*row_index].node,
                    BrowserNode::Relationship(relationship)
                        if relationship.outcome.resolved_target()
                            == Some(&SdkDeclarationIdentity::Aggregate(first.clone()))
                )
            })
            .unwrap();
        state.handle_key(KeyCode::Enter);
        assert_eq!(state.relationship_focus, Some(first.clone()));
        assert_ne!(state.relationship_focus, Some(second.clone()));
        state.handle_key(KeyCode::Backspace);

        state.browser_selection = state
            .filtered_rows
            .iter()
            .position(|row_index| {
                matches!(
                    &state.browser_rows[*row_index].node,
                    BrowserNode::Relationship(relationship)
                        if relationship.kind == SdkDeclarationRelationshipKind::Extends
                )
            })
            .unwrap();
        state.handle_key(KeyCode::Enter);
        assert_eq!(state.relationship_focus, Some(base.clone()));
        assert!(matches!(
            state
                .filtered_rows
                .get(state.browser_selection)
                .and_then(|index| state.browser_rows.get(*index))
                .map(|row| &row.node),
            Some(BrowserNode::Aggregate { identity, .. }) if *identity == base
        ));
    }

    #[test]
    fn sdk_declaration_tree_keeps_ambiguous_and_unsupported_evidence_visible() {
        let mut state = state();
        let actor = SdkDeclarationIdentity::Aggregate(AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        });
        let vector = SdkDeclarationIdentity::Aggregate(AggregateIdentity {
            package: "Core".into(),
            owner_kind: AggregateKind::Struct,
            owner: "Vector".into(),
        });
        state.index.replace_relationships(
            &actor,
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship {
                kind: SdkDeclarationRelationshipKind::Extends,
                source: actor.clone(),
                outcome: SdkDeclarationRelationshipOutcome::Ambiguous {
                    candidates: vec![actor.clone(), vector.clone()],
                    diagnostic: "two exact super endpoints remain viable; neither was selected"
                        .into(),
                },
            }],
        );
        state.expanded_packages.insert("Engine".into());
        state.expanded_aggregates.insert(match &actor {
            SdkDeclarationIdentity::Aggregate(identity) => identity.clone(),
            SdkDeclarationIdentity::Function(_) => unreachable!(),
        });
        state.rebuild_browser();
        state.browser_selection = state
            .filtered_rows
            .iter()
            .position(|row_index| {
                matches!(
                    &state.browser_rows[*row_index].node,
                    BrowserNode::Relationship(relationship)
                        if relationship.kind == SdkDeclarationRelationshipKind::Extends
                )
            })
            .unwrap();

        let screen = rendered(&mut state);
        assert!(screen.contains("extends: <ambiguous: 2 candidates>"));
        assert!(screen.contains("implements: <unsupported>"));
        assert!(screen.contains("Status: ambiguous"));
        assert!(screen.contains("Candidate (not selected)"));
        assert!(!state.dirty);

        state.index.replace_relationships(
            &actor,
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship::missing(
                SdkDeclarationRelationshipKind::Extends,
                actor.clone(),
                "non-null super pointer did not resolve to a retained exact aggregate",
            )],
        );
        state.rebuild_browser();
        state.browser_selection = state
            .filtered_rows
            .iter()
            .position(|row_index| {
                matches!(
                    &state.browser_rows[*row_index].node,
                    BrowserNode::Relationship(relationship)
                        if relationship.kind == SdkDeclarationRelationshipKind::Extends
                )
            })
            .unwrap();
        let screen = rendered(&mut state);
        assert!(screen.contains("extends: <missing evidence>"));
        assert!(screen.contains("Status: missing"));
        assert!(screen.contains("Diagnostic:"));

        state.index.replace_relationships(
            &actor,
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship {
                kind: SdkDeclarationRelationshipKind::Extends,
                source: actor.clone(),
                outcome: SdkDeclarationRelationshipOutcome::Cyclic {
                    chain: vec![actor.clone(), vector],
                    diagnostic: "captured extends relationship contains an exact declaration cycle"
                        .into(),
                },
            }],
        );
        state.rebuild_browser();
        state.browser_selection = state
            .filtered_rows
            .iter()
            .position(|row_index| {
                matches!(
                    &state.browser_rows[*row_index].node,
                    BrowserNode::Relationship(relationship)
                        if relationship.kind == SdkDeclarationRelationshipKind::Extends
                )
            })
            .unwrap();
        let screen = rendered(&mut state);
        assert!(screen.contains("extends: <cyclic>"));
        assert!(screen.contains("Status: cyclic"));
        assert!(screen.contains("Diagnostic:"));
        assert!(!state.dirty);
    }

    #[test]
    fn layout_groups_support_assignment_sorting_and_independent_viewports() {
        let mut state = state();
        state.saved_view = SavedView::Layout;
        state.saved_selection = 0;
        state.toggle_selected_layout_group();
        state.layout_sort = LayoutSort::Name;
        state.apply_layout_sort().unwrap();
        assert_eq!(state.manifest.layout.groups[0].items.len(), 2);

        state.manifest.layout.add_group("Actor".into()).unwrap();
        select(&mut state, "Location");
        state.add_selected_with_alias("Z_LOCATION".into()).unwrap();
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "Z_LOCATION"),
        );
        state.handle_key(KeyCode::Char('m'));
        state.handle_key(KeyCode::Up);
        state.handle_key(KeyCode::Enter);
        assert!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Actor")
                .unwrap()
                .items
                .contains(&"Z_LOCATION".into())
        );

        state.browser_capacity = 1;
        state.saved_capacity = 1;
        state.active_pane = Pane::Saved;
        state.move_active_selection(1);
        assert_eq!(state.browser_top, 0);
        assert_eq!(state.saved_top, state.saved_selection);
    }

    fn focus_layout_row(state: &mut TuiState, predicate: impl Fn(&LayoutRow) -> bool) {
        state.active_pane = Pane::Saved;
        state.saved_view = SavedView::Layout;
        state.saved_selection = state
            .layout_rows()
            .iter()
            .position(predicate)
            .expect("layout row");
        state.remember_visible_layout_selection();
    }

    fn rendered(state: &mut TuiState) -> String {
        const WIDTH: u16 = 120;
        const HEIGHT: u16 = 34;
        let backend = ratatui::backend::TestBackend::new(WIDTH, HEIGHT);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, state)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..HEIGHT)
            .map(|row| {
                (0..WIDTH)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn destination_picker_is_filterable_cancellable_and_commits_one_atomic_move() {
        let mut state = state();
        state.manifest.layout.add_group("World".into()).unwrap();
        state.manifest.layout.add_group("Actor".into()).unwrap();
        state
            .manifest
            .layout
            .assign_to_group("LOCATION", UNASSIGNED_GROUP)
            .unwrap();
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "LOCATION"),
        );
        state.dirty = false;
        let original = state.manifest.layout.clone();

        state.handle_key(KeyCode::Char('m'));
        let picker = rendered(&mut state);
        assert!(picker.contains("Move LOCATION to Layout Group"));
        assert!(picker.contains("World"));
        assert!(picker.contains("Actor"));
        assert!(picker.contains("Unassigned  [current]"));
        assert!(picker.find("World").unwrap() < picker.find("Actor").unwrap());
        assert!(picker.find("Actor").unwrap() < picker.find("Unassigned  [current]").unwrap());
        assert_eq!(state.manifest.layout, original);
        assert!(!state.dirty);

        state.handle_key(KeyCode::Esc);
        assert_eq!(state.manifest.layout, original);
        assert!(!state.dirty);

        state.handle_key(KeyCode::Char('m'));
        state.handle_key(KeyCode::Char('w'));
        assert!(rendered(&mut state).contains("filter: w"));
        state.handle_key(KeyCode::Enter);
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "World")
                .unwrap()
                .items
                .last()
                .map(String::as_str),
            Some("LOCATION")
        );
        assert!(state.dirty);
        assert!(
            matches!(state.selected_layout_row(), Some(LayoutRow::Item { name, .. }) if name == "LOCATION")
        );

        state.dirty = false;
        let moved = state.manifest.layout.clone();
        state.handle_key(KeyCode::Char('m'));
        state.handle_key(KeyCode::Enter);
        assert_eq!(state.manifest.layout, moved);
        assert!(!state.dirty);
    }

    #[test]
    fn grab_moves_by_stable_identity_and_escape_restores_the_exact_order() {
        let mut state = state();
        state.manifest.layout.add_group("World".into()).unwrap();
        for item in ["A", "B", "C"] {
            state
                .manifest
                .layout
                .assign_to_group(item, "World")
                .unwrap();
        }
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "B"),
        );
        state.dirty = false;
        let original = state.manifest.layout.clone();

        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::End);
        assert!(rendered(&mut state).contains("GRABBED item B"));
        assert_eq!(state.manifest.layout.groups[1].items, ["A", "C", "B"]);
        assert!(
            matches!(state.selected_layout_row(), Some(LayoutRow::Item { name, .. }) if name == "B")
        );
        assert!(!state.dirty);

        state.handle_key(KeyCode::Esc);
        assert_eq!(state.manifest.layout, original);
        assert!(!state.dirty);

        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::Char(' '));
        assert_eq!(state.manifest.layout, original);
        assert!(!state.dirty);

        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::Home);
        state.handle_key(KeyCode::Char(' '));
        assert_eq!(state.manifest.layout.groups[1].items, ["B", "A", "C"]);
        assert!(state.dirty);
        assert!(
            matches!(state.selected_layout_row(), Some(LayoutRow::Item { name, .. }) if name == "B")
        );

        let at_item_boundary = state.manifest.layout.clone();
        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::Up);
        assert_eq!(state.manifest.layout, at_item_boundary);
        state.handle_key(KeyCode::Esc);

        state.manifest.layout.add_group("Actor".into()).unwrap();
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Group { name, .. } if name == "World"),
        );
        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::Down);
        state.handle_key(KeyCode::Enter);
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .map(|group| group.name.as_str())
                .collect::<Vec<_>>(),
            ["Name Decoders", "Actor", "World", "Unassigned"]
        );
        assert!(matches!(
            state.selected_layout_row(),
            Some(LayoutRow::Group { name, .. }) if name == "World"
        ));

        state.handle_key(KeyCode::Enter);
        assert!(state.collapsed_layout_groups.contains("World"));
        assert!(matches!(
            state.selected_layout_row(),
            Some(LayoutRow::Group { name, .. }) if name == "World"
        ));
        state.handle_key(KeyCode::Enter);
        assert!(!state.collapsed_layout_groups.contains("World"));

        let at_group_boundary = state.manifest.layout.clone();
        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::End);
        assert_eq!(state.manifest.layout, at_group_boundary);
        state.handle_key(KeyCode::Esc);

        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Group { name, .. } if name == UNASSIGNED_GROUP),
        );
        state.handle_key(KeyCode::Char(' '));
        assert!(matches!(state.input_mode, InputMode::Normal));
        assert!(state.message.contains("cannot be grabbed or moved"));
    }
}
