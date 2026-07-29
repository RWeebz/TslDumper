use crate::canonical_names::CanonicalDisplayProjection;
#[cfg(test)]
use crate::canonical_names::CanonicalIdentity;
use crate::offset_generator::{
    ReflectionSelection, ReflectionSelector, SelectionManifest, SelectionResolution,
    classify_manifest, save_manifest, suggested_alias, validate_alias,
};
use crate::runtime_selection::{RuntimeDiscoveryRequest, RuntimeDiscoveryTargetId};
use crate::sdk_browser::{
    BrowserActivation, BrowserIdentity, BrowserRow as ProjectedBrowserRow,
    BrowserRowKind as ProjectedBrowserRowKind, BrowserSort, DeclarationKind, KindScope,
    SdkDeclarationBrowser,
};
use crate::sdk_snapshot::{
    AggregateIdentity, BoundaryKind, SdkCapabilities, SdkDeclarationRelationship,
    SdkDeclarationRelationshipOutcome, SdkFunction, SdkPropertyIdentity, SdkSelector, SdkSnapshot,
};
#[cfg(test)]
use crate::sdk_snapshot::{
    SdkDeclarationIdentity, SdkDeclarationRelationshipKind, SdkFunctionIdentity,
};
use crate::sdk_traversal::SdkTraversalSession;
use crate::selected_layout::{SelectedOffsetLayout, UNASSIGNED_GROUP};
use anyhow::Context;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseEvent, MouseEventKind,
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
use ratatui::widgets::{Block, Borders, Clear, Gauge, List, ListItem, Paragraph, Wrap};
use std::collections::BTreeSet;
use std::io::Stdout;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Browser,
    Saved,
    Details,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SaveAction {
    Only,
    Generate,
    Stop,
    Publish,
    Recapture,
}

impl SaveAction {
    fn title(self) -> &'static str {
        match self {
            Self::Only | Self::Stop => "Save",
            Self::Generate => "Save and generate",
            Self::Publish => "Save and publish",
            Self::Recapture => "Save and recapture",
        }
    }

    fn total_steps(self) -> usize {
        match self {
            Self::Generate => 2,
            Self::Only | Self::Stop | Self::Publish | Self::Recapture => 1,
        }
    }

    fn attachment_note(self) -> &'static str {
        match self {
            Self::Recapture => "TUI closes before locating and attaching to TslGame.",
            Self::Only | Self::Generate | Self::Stop | Self::Publish => {
                "TslGame stays detached; captured evidence only."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SaveProgress {
    action: SaveAction,
    completed_steps: usize,
}

impl SaveProgress {
    fn stage(self) -> &'static str {
        match (self.action, self.completed_steps) {
            (action, completed) if completed == action.total_steps() => "Complete",
            (_, 0) => "Saving manifest",
            (SaveAction::Generate, 1) => "Generating artifacts",
            _ => "Finalizing",
        }
    }

    fn ratio(self) -> f64 {
        self.completed_steps as f64 / self.action.total_steps() as f64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AliasAction {
    Add(Vec<SdkSelector>),
    Rename(usize),
    RenameOutput(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AliasEditorState {
    buffer: String,
    action: AliasAction,
    error: Option<String>,
    edited: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum InputMode {
    Normal,
    Search(String),
    Alias(AliasEditorState),
    GroupName {
        buffer: String,
        rename: Option<usize>,
    },
    GroupPicker(GroupPickerState),
    KindFilter(KindFilterState),
    LayoutGrab(LayoutGrabState),
    Notice(NoticeState),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GroupPickerAction {
    Add {
        path: Vec<SdkSelector>,
        alias: String,
    },
    Move {
        item: String,
        current_group: String,
    },
}

impl GroupPickerAction {
    fn current_group(&self) -> Option<&str> {
        match self {
            Self::Add { .. } => None,
            Self::Move { current_group, .. } => Some(current_group),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupPickerState {
    action: GroupPickerAction,
    filter: String,
    highlighted: usize,
    error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NoticeState {
    title: String,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct KindFilterState {
    draft: KindScope,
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
    pub identity: SdkPropertyIdentity,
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
    PackagePath {
        identity: BrowserIdentity,
        label: String,
        raw_packages: Vec<String>,
    },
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
    Enum {
        identity: crate::sdk_snapshot::SdkEnumIdentity,
        display_name: String,
    },
    EnumVariant {
        enumeration: crate::sdk_snapshot::SdkEnumIdentity,
        raw_name: String,
        display_name: String,
        value: i64,
    },
    SearchResult {
        target: BrowserIdentity,
        label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserTreeRow {
    pub depth: u16,
    pub node: BrowserNode,
}

fn projected_browser_tree_row(row: ProjectedBrowserRow) -> BrowserTreeRow {
    let node = match row.kind {
        ProjectedBrowserRowKind::PackagePath { raw_packages } => BrowserNode::PackagePath {
            identity: row.identity,
            label: row.label,
            raw_packages,
        },
        ProjectedBrowserRowKind::ExactPackage { raw_package } => BrowserNode::Package(raw_package),
        ProjectedBrowserRowKind::Aggregate { identity } => BrowserNode::Aggregate {
            identity,
            cpp_name: row.label,
        },
        ProjectedBrowserRowKind::Enum { identity } => BrowserNode::Enum {
            identity,
            display_name: row.label,
        },
        ProjectedBrowserRowKind::Metaclass { owner, name } => {
            BrowserNode::Metaclass { owner, name }
        }
        ProjectedBrowserRowKind::Relationship { relationship } => {
            BrowserNode::Relationship(relationship)
        }
        ProjectedBrowserRowKind::DeclarationSection {
            browsed,
            owner,
            inheritance_distance,
            ancestor_chain,
        } => BrowserNode::DeclarationSection {
            browsed,
            owner,
            inheritance_distance,
            ancestor_chain,
        },
        ProjectedBrowserRowKind::Property {
            selector,
            owner,
            name,
            display_name,
            cpp_type,
            offset,
            declaration_index,
            size,
            boundary,
            target,
            inheritance_distance,
            ancestor_chain,
            ..
        } => BrowserNode::Property(BrowserRow {
            identity: SdkPropertyIdentity {
                owner,
                name,
                offset,
                declaration_index,
            },
            selector,
            display_name,
            cpp_type,
            offset,
            size,
            boundary,
            target,
            inherited: inheritance_distance != 0,
            inheritance_distance,
            ancestor_chain,
        }),
        ProjectedBrowserRowKind::Function {
            identity,
            display_name,
            function,
            inheritance_distance,
            ancestor_chain,
            override_relationship,
        } => BrowserNode::Function {
            owner: identity.owner,
            function,
            display_name,
            inheritance_distance,
            ancestor_chain,
            override_relationship,
        },
        ProjectedBrowserRowKind::EnumVariant {
            enumeration,
            raw_name,
            value,
        } => BrowserNode::EnumVariant {
            enumeration,
            raw_name,
            display_name: row.label,
            value,
        },
        ProjectedBrowserRowKind::SearchResult { target, .. } => BrowserNode::SearchResult {
            target,
            label: row.label,
        },
    };
    BrowserTreeRow {
        depth: row.depth,
        node,
    }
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

impl LayoutRow {
    fn anchor(&self) -> LayoutSelectionAnchor {
        match self {
            Self::Group { name, .. } => LayoutSelectionAnchor::Group(name.clone()),
            Self::Item { name, .. } => LayoutSelectionAnchor::Item(name.clone()),
        }
    }
}

pub struct TuiState {
    index: Arc<SdkSnapshot>,
    presentation: Arc<CanonicalDisplayProjection>,
    browser: SdkDeclarationBrowser,
    capabilities: SdkCapabilities,
    pub manifest: SelectionManifest,
    pub resolutions: Vec<SelectionResolution>,
    pub browser_rows: Vec<BrowserTreeRow>,
    filtered_rows: Vec<usize>,
    browser_row_count: usize,
    search: String,
    search_pending_since: Option<Instant>,
    expanded_packages: BTreeSet<String>,
    expanded_aggregates: BTreeSet<AggregateIdentity>,
    collapsed_layout_groups: BTreeSet<String>,
    traversal: SdkTraversalSession,
    relationship_focus: Option<AggregateIdentity>,
    browser_selection: usize,
    saved_selection: usize,
    layout_selection: Option<LayoutSelectionAnchor>,
    browser_top: usize,
    saved_top: usize,
    details_scroll: u16,
    browser_horizontal_scroll: u16,
    saved_horizontal_scroll: u16,
    details_horizontal_scroll: u16,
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
    vim_g_pending: bool,
    save_progress: Option<SaveProgress>,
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
    SaveAndPublish(RuntimeDiscoveryRequest),
    Recapture,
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
        Self::new_with_presentation_and_scope(
            index,
            presentation,
            KindScope::all(),
            manifest,
            manifest_path,
            output_path,
        )
    }

    pub fn new_with_presentation_and_scope(
        index: SdkSnapshot,
        presentation: CanonicalDisplayProjection,
        kind_scope: KindScope,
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
        let index = Arc::new(index);
        let presentation = Arc::new(presentation);
        let mut browser = SdkDeclarationBrowser::new(index.clone(), presentation.clone());
        browser.set_kind_scope(kind_scope);
        let mut state = Self {
            index,
            presentation,
            browser,
            capabilities,
            manifest,
            resolutions,
            browser_rows: Vec::new(),
            filtered_rows: Vec::new(),
            browser_row_count: 0,
            search: String::new(),
            search_pending_since: None,
            expanded_packages: BTreeSet::new(),
            expanded_aggregates: BTreeSet::new(),
            collapsed_layout_groups: BTreeSet::new(),
            traversal: SdkTraversalSession::default(),
            relationship_focus: None,
            browser_selection: 0,
            saved_selection: 0,
            layout_selection,
            browser_top: 0,
            saved_top: 0,
            details_scroll: 0,
            browser_horizontal_scroll: 0,
            saved_horizontal_scroll: 0,
            details_horizontal_scroll: 0,
            browser_capacity: 64,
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
            vim_g_pending: false,
            save_progress: None,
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
        self.selected_browser_tree_row()
            .and_then(|row| match &row.node {
                BrowserNode::Property(property) => Some(property),
                BrowserNode::Package(_)
                | BrowserNode::PackagePath { .. }
                | BrowserNode::Aggregate { .. }
                | BrowserNode::Metaclass { .. }
                | BrowserNode::Relationship(_)
                | BrowserNode::DeclarationSection { .. }
                | BrowserNode::Function { .. }
                | BrowserNode::Enum { .. }
                | BrowserNode::EnumVariant { .. }
                | BrowserNode::SearchResult { .. } => None,
            })
    }

    fn selected_browser_tree_row(&self) -> Option<&BrowserTreeRow> {
        let local_index = self.browser_selection.checked_sub(self.browser_top)?;
        self.browser_rows.get(local_index)
    }

    fn active_path(&self) -> Option<Vec<SdkSelector>> {
        self.traversal
            .selectors_with(
                &self.index,
                &self.presentation,
                &self.selected_browser_row()?.identity,
            )
            .ok()
    }

    fn selected_composed_offset(&self) -> Option<u64> {
        self.traversal
            .preview(
                &self.index,
                &self.presentation,
                &self.selected_browser_row()?.identity,
            )
            .ok()
            .map(|step| step.accumulated_offset)
    }

    fn rebuild_browser(&mut self) {
        if !self.browser.owns_snapshot(&self.index) {
            let scope = self.browser.kind_scope().clone();
            self.browser =
                SdkDeclarationBrowser::new(self.index.clone(), self.presentation.clone());
            self.browser.set_kind_scope(scope);
        }
        self.browser.set_search(self.search.clone());
        self.browser.set_sort(self.browser_sort);
        let selected = self.browser.selected_identity().cloned();
        for package in self.expanded_packages.clone() {
            self.browser
                .reveal_identity(&BrowserIdentity::ExactPackage(package));
        }
        for identity in self.expanded_aggregates.clone() {
            self.browser
                .reveal_identity(&BrowserIdentity::Aggregate(identity));
        }
        if let Some(identity) = self
            .traversal
            .current_owner()
            .or(self.relationship_focus.as_ref())
        {
            self.browser
                .reveal_identity(&BrowserIdentity::Aggregate(identity.clone()));
        }
        if let Some(selected) = selected {
            self.browser.select(&selected);
        }
        self.refresh_browser_projection();
    }

    fn refresh_browser_projection(&mut self) {
        let mut view = self
            .browser
            .view(self.browser_top, self.browser_capacity.max(1));
        self.browser_row_count = view.total_rows;
        if self.browser.selected_identity().is_none() && self.browser_row_count != 0 {
            self.browser.select_rank(0);
        }
        self.browser_selection = self.browser.selected_rank().unwrap_or(0);
        let previous_top = self.browser_top;
        ensure_index_visible(
            self.browser_selection,
            self.browser_capacity,
            &mut self.browser_top,
        );
        if self.browser_top != previous_top {
            view = self
                .browser
                .view(self.browser_top, self.browser_capacity.max(1));
        }
        self.browser_rows = view
            .rows
            .into_iter()
            .map(projected_browser_tree_row)
            .collect();
        self.filtered_rows = (0..self.browser_rows.len()).collect();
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
        self.add_path_with_alias_to_group(path, alias, UNASSIGNED_GROUP)
    }

    fn add_path_with_alias_to_group(
        &mut self,
        path: Vec<SdkSelector>,
        alias: String,
        destination: &str,
    ) -> anyhow::Result<()> {
        if !self.capabilities.select_reflected_properties {
            anyhow::bail!("the loaded SDK authority cannot select reflected properties");
        }
        self.validate_unique_alias(&alias, None)?;

        let mut candidate = self.manifest.clone();
        candidate.reflection.push(ReflectionSelection {
            name: alias.clone(),
            selector: ReflectionSelector::ExactPath { path },
        });
        candidate.reconcile_layout()?;
        candidate.layout.assign_to_group(&alias, destination)?;

        self.manifest = candidate;
        self.collapsed_layout_groups.remove(destination);
        self.saved_view = SavedView::Layout;
        self.layout_sort = LayoutSort::Layout;
        self.layout_selection = Some(LayoutSelectionAnchor::Item(alias));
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

    fn rename_output(&mut self, item: &str, output_name: String) -> anyhow::Result<()> {
        if self
            .manifest
            .layout
            .set_output_name(item, output_name.clone())?
        {
            self.dirty = true;
            self.message = format!("{item} will be emitted as {output_name}");
        }
        Ok(())
    }

    fn toggle_selected_output(&mut self) -> anyhow::Result<()> {
        let LayoutRow::Item { name, .. } = self
            .selected_layout_row()
            .context("no output-layout item is selected")?
        else {
            anyhow::bail!("select an output-layout item to enable or disable it");
        };
        let enabled = !self.manifest.layout.is_enabled(&name);
        let required = self.manifest.required_output_symbols()?;
        if !enabled && required.contains(&name) {
            anyhow::bail!(
                "x unavailable: {name} is a required publication item and must remain enabled"
            );
        }
        if self
            .manifest
            .layout
            .set_enabled(&name, enabled, &required)?
        {
            self.dirty = true;
            self.message = format!(
                "{name} {} generated output",
                if enabled {
                    "enabled for"
                } else {
                    "disabled from"
                }
            );
        }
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

    fn alias_validation_error(&self, alias: &str, action: &AliasAction) -> Option<String> {
        match action {
            AliasAction::Add(_) => self.validate_unique_alias(alias, None),
            AliasAction::Rename(index) => self.validate_unique_alias(alias, Some(*index)),
            AliasAction::RenameOutput(item) => {
                let mut layout = self.manifest.layout.clone();
                layout.set_output_name(item, alias.to_owned()).map(|_| ())
            }
        }
        .err()
        .map(|error| error.to_string())
    }

    fn begin_alias_editor(&mut self, buffer: String, action: AliasAction) {
        let error = self.alias_validation_error(&buffer, &action);
        self.input_mode = InputMode::Alias(AliasEditorState {
            buffer,
            action,
            error,
            edited: false,
        });
        self.message.clear();
    }

    fn show_notice(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.input_mode = InputMode::Notice(NoticeState {
            title: title.into(),
            message: message.into(),
        });
    }

    fn begin_add_alias(&mut self) {
        if !self.capabilities.select_reflected_properties {
            self.show_notice(
                "Unable to add selected offset",
                "The loaded SDK authority cannot select reflected properties.",
            );
            return;
        }
        let Some(path) = self.active_path() else {
            self.show_notice(
                "Unable to add selected offset",
                "Select an SDK property row in the Browser, then press a again.",
            );
            return;
        };
        let alias = path
            .last()
            .map(|step| suggested_alias(&step.property))
            .unwrap_or_default();
        self.begin_alias_editor(alias, AliasAction::Add(path));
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
        self.manifest.layout.remove_item(&removed.name)?;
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
                "{} cannot make a Runtime Publication Selection; use a Current-Invocation Semantic Authority SDK index",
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
        self.browser.select_rank(self.browser_selection);
        let projected = self
            .browser
            .selected_row()
            .context("no SDK tree node is selected")?;
        match self.browser.activate_selected() {
            BrowserActivation::Toggled(identity) => {
                match identity {
                    BrowserIdentity::ExactPackage(package) => {
                        if !self.expanded_packages.remove(&package) {
                            self.expanded_packages.insert(package);
                        }
                    }
                    BrowserIdentity::Aggregate(identity) => {
                        if !self.expanded_aggregates.remove(&identity) {
                            self.expanded_aggregates.insert(identity);
                        }
                    }
                    _ => {}
                }
                self.refresh_browser_projection();
                return Ok(());
            }
            BrowserActivation::Revealed(identity) => {
                self.search.clear();
                self.browser_selection = self.browser.selected_rank().unwrap_or(0);
                ensure_index_visible(
                    self.browser_selection,
                    self.browser_capacity,
                    &mut self.browser_top,
                );
                self.refresh_browser_projection();
                self.message = if let Some(property) = self.selected_browser_row()
                    && property.boundary == BoundaryKind::InlineStruct
                    && let Some(target) = &property.target
                {
                    format!(
                        "revealed exact declaration {identity:?} -> {target}; Enter again traverses +0x{:X}",
                        property.offset
                    )
                } else {
                    format!("revealed exact declaration {identity:?}")
                };
                return Ok(());
            }
            BrowserActivation::EnumNavigated { target, .. } => {
                self.browser_selection = self.browser.selected_rank().unwrap_or(0);
                ensure_index_visible(
                    self.browser_selection,
                    self.browser_capacity,
                    &mut self.browser_top,
                );
                self.refresh_browser_projection();
                self.message = format!("navigated to exact enum {target}");
                return Ok(());
            }
            BrowserActivation::RelationshipNavigated { target, kind, .. } => {
                self.relationship_focus = Some(target.clone());
                self.expanded_packages.insert(target.package.clone());
                self.expanded_aggregates.insert(target.clone());
                self.browser_selection = self.browser.selected_rank().unwrap_or(0);
                ensure_index_visible(
                    self.browser_selection,
                    self.browser_capacity,
                    &mut self.browser_top,
                );
                self.refresh_browser_projection();
                self.message = format!("navigated exact {kind} target {target}");
                return Ok(());
            }
            BrowserActivation::Unavailable(diagnostic) => anyhow::bail!(diagnostic),
            BrowserActivation::None => {}
        }

        let row = match projected.kind {
            ProjectedBrowserRowKind::Metaclass { .. } => {
                anyhow::bail!(
                    "reflection metaclass is an aggregate fact, not a navigable relationship"
                )
            }
            ProjectedBrowserRowKind::Relationship { .. } => {
                anyhow::bail!("relationship did not produce an exact navigation outcome")
            }
            ProjectedBrowserRowKind::DeclarationSection { .. } => {
                anyhow::bail!("declaration section did not respond to expansion")
            }
            ProjectedBrowserRowKind::Function { .. } => {
                anyhow::bail!("function declarations have no composable offset boundary")
            }
            ProjectedBrowserRowKind::Property {
                owner,
                name,
                offset,
                declaration_index,
                ..
            } => SdkPropertyIdentity {
                owner,
                name,
                offset,
                declaration_index,
            },
            ProjectedBrowserRowKind::PackagePath { .. }
            | ProjectedBrowserRowKind::ExactPackage { .. }
            | ProjectedBrowserRowKind::Aggregate { .. }
            | ProjectedBrowserRowKind::Enum { .. } => {
                anyhow::bail!("declaration did not respond to expansion")
            }
            ProjectedBrowserRowKind::EnumVariant { .. } => {
                anyhow::bail!("enum variants have no navigable offset boundary")
            }
            ProjectedBrowserRowKind::SearchResult { .. } => {
                anyhow::bail!("search result did not reveal its exact declaration")
            }
        };
        let step = self
            .traversal
            .enter(&self.index, &self.presentation, &row)
            .map_err(anyhow::Error::new)?;
        let target = step
            .target
            .context("shared traversal accepted an inline property without a target")?;
        self.relationship_focus = None;
        self.expanded_packages.insert(target.package.clone());
        self.expanded_aggregates.insert(target.clone());
        self.rebuild_browser();
        if let Some(target) = self.traversal.current_owner() {
            let identity = BrowserIdentity::Aggregate(target.clone());
            self.browser.select(&identity);
            self.browser_selection = self.browser.selected_rank().unwrap_or(0);
            ensure_index_visible(
                self.browser_selection,
                self.browser_capacity,
                &mut self.browser_top,
            );
            self.refresh_browser_projection();
        }
        Ok(())
    }

    pub fn breadcrumb_back(&mut self) {
        if self.browser.back_navigation().is_some() {
            self.relationship_focus = None;
            self.browser_selection = self.browser.selected_rank().unwrap_or(0);
            ensure_index_visible(
                self.browser_selection,
                self.browser_capacity,
                &mut self.browser_top,
            );
            self.refresh_browser_projection();
            return;
        }
        if !self.traversal.back() {
            if self.relationship_focus.take().is_some() {
                self.rebuild_browser();
            }
            return;
        }
        self.rebuild_browser();
    }

    #[cfg(test)]
    pub fn set_search(&mut self, value: String) {
        self.apply_search(value);
    }

    fn apply_search(&mut self, value: String) -> bool {
        if self.search == value {
            return false;
        }
        self.search = value;
        self.rebuild_browser();
        true
    }

    fn apply_pending_search(&mut self, now: Instant) -> bool {
        let Some(changed_at) = self.search_pending_since else {
            return false;
        };
        if now.saturating_duration_since(changed_at) < SEARCH_DEBOUNCE {
            return false;
        }
        let InputMode::Search(buffer) = &self.input_mode else {
            self.search_pending_since = None;
            return false;
        };
        let query = buffer.clone();
        self.search_pending_since = None;
        self.apply_search(query)
    }

    fn search_debounce_remaining(&self, now: Instant) -> Option<Duration> {
        let changed_at = self.search_pending_since?;
        Some(SEARCH_DEBOUNCE.saturating_sub(now.saturating_duration_since(changed_at)))
    }

    #[cfg(test)]
    pub fn save_only(&mut self) -> anyhow::Result<()> {
        save_manifest(&self.manifest_path, &self.manifest)?;
        self.complete_save_action(SaveAction::Only)
    }

    fn begin_save_action(&mut self, action: SaveAction) {
        if self.save_progress.is_some() {
            return;
        }
        self.quit_confirmation = false;
        self.vim_g_pending = false;
        self.message.clear();
        self.save_progress = Some(SaveProgress {
            action,
            completed_steps: 0,
        });
    }

    fn advance_save_progress(&mut self) -> bool {
        let Some(progress) = self.save_progress else {
            return false;
        };
        if progress.completed_steps == progress.action.total_steps() {
            self.save_progress = None;
            let result = self.complete_save_action(progress.action);
            self.report(result);
            return true;
        }

        let result = match progress.completed_steps {
            0 => save_manifest(&self.manifest_path, &self.manifest),
            1 if progress.action == SaveAction::Generate => {
                crate::selected_publication::generate_artifacts(
                    &self.index,
                    &self.manifest,
                    &self.output_path,
                )
                .map(|_| ())
            }
            _ => Ok(()),
        };
        match result {
            Ok(()) => {
                if let Some(current) = &mut self.save_progress {
                    current.completed_steps += 1;
                }
            }
            Err(error) => {
                self.save_progress = None;
                self.message = format!("{} failed: {error:#}", progress.action.title());
            }
        }
        true
    }

    fn complete_save_action(&mut self, action: SaveAction) -> anyhow::Result<()> {
        match action {
            SaveAction::Only => {
                self.dirty = false;
                self.message = format!("saved {}", self.manifest_path.display());
            }
            SaveAction::Generate => {
                self.dirty = false;
                self.refresh_resolutions();
                self.message = format!(
                    "saved manifest and generated {} plus {}",
                    self.output_path.display(),
                    crate::selected_publication::runtime_sdk_path_for(&self.output_path).display()
                );
            }
            SaveAction::Stop => {
                self.dirty = false;
                self.message = format!("saved {}", self.manifest_path.display());
                let request = self.manifest.runtime_request()?;
                self.exit_action = Some(RuntimeSelectionAction::SaveOnly(request));
                self.should_quit = true;
            }
            SaveAction::Publish => {
                let request = self.manifest.runtime_request()?;
                self.dirty = false;
                self.exit_action = Some(RuntimeSelectionAction::SaveAndPublish(request));
                self.should_quit = true;
            }
            SaveAction::Recapture => {
                self.dirty = false;
                self.exit_action = Some(RuntimeSelectionAction::Recapture);
                self.should_quit = true;
            }
        }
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
                let captured = self
                    .index
                    .runtime_target_outcomes
                    .iter()
                    .find(|outcome| outcome.target == target)
                    .map_or_else(
                        || "capture: no eager outcome".to_owned(),
                        |outcome| {
                            let blockers = (!outcome.blocked_by.is_empty()).then(|| {
                                format!(
                                    " blocked_by={}",
                                    outcome
                                        .blocked_by
                                        .iter()
                                        .map(|blocker| format!("{blocker:?}"))
                                        .collect::<Vec<_>>()
                                        .join(",")
                                )
                            });
                            format!(
                                "capture: {:?}{}",
                                outcome.outcome.status(),
                                blockers.unwrap_or_default()
                            )
                        },
                    );
                format!(
                    "[{}] target {} | {} | prerequisites: {} | aliases: {}{}{}",
                    if selected { "x" } else { " " },
                    target.label(),
                    captured,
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

    fn layout_item_required(&self, name: &str) -> bool {
        self.manifest
            .required_output_symbols()
            .is_ok_and(|required| required.contains(name))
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
            action: GroupPickerAction::Move {
                item: name,
                current_group,
            },
            filter: String::new(),
            highlighted,
            error: None,
        });
        self.message.clear();
        Ok(())
    }

    fn begin_add_group_picker(
        &mut self,
        path: Vec<SdkSelector>,
        alias: String,
    ) -> anyhow::Result<()> {
        let highlighted = self
            .manifest
            .layout
            .groups
            .iter()
            .position(|group| group.name == UNASSIGNED_GROUP)
            .context("Selected Offset Layout does not contain the reserved Unassigned group")?;
        self.input_mode = InputMode::GroupPicker(GroupPickerState {
            action: GroupPickerAction::Add { path, alias },
            filter: String::new(),
            highlighted,
            error: None,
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
                self.message = match &picker.action {
                    GroupPickerAction::Add { alias, .. } => {
                        format!("add of {alias} cancelled; nothing was added")
                    }
                    GroupPickerAction::Move { item, .. } => {
                        format!("group assignment for {item} cancelled; layout unchanged")
                    }
                };
            }
            KeyCode::Backspace => {
                picker.filter.pop();
                picker.highlighted = 0;
                picker.error = None;
                self.input_mode = InputMode::GroupPicker(picker);
            }
            KeyCode::Char(character) => {
                picker.filter.push(character);
                picker.highlighted = 0;
                picker.error = None;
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
                    picker.error = Some(format!(
                        "No Layout Group matches '{}'. Edit the filter or press Esc to cancel.",
                        picker.filter
                    ));
                    self.input_mode = InputMode::GroupPicker(picker);
                    return;
                };
                match picker.action.clone() {
                    GroupPickerAction::Add { path, alias } => {
                        match self.add_path_with_alias_to_group(path, alias.clone(), &destination) {
                            Ok(()) => {
                                self.input_mode = InputMode::Normal;
                                self.restore_layout_selection();
                                self.message = if destination == UNASSIGNED_GROUP {
                                    format!(
                                        "added {alias} to [Unassigned]; generation remains blocked until it is moved to a named Layout Group"
                                    )
                                } else {
                                    format!("added {alias} to [{destination}]")
                                };
                            }
                            Err(error) => {
                                picker.error = Some(format!(
                                    "Could not add {alias} to [{destination}]: {error}. Nothing was added."
                                ));
                                self.input_mode = InputMode::GroupPicker(picker);
                            }
                        }
                    }
                    GroupPickerAction::Move { item, .. } => {
                        match self.manifest.layout.assign_to_group(&item, &destination) {
                            Ok(false) => {
                                self.message = format!(
                                    "{item} already belongs to [{destination}]; layout unchanged"
                                );
                                self.input_mode = InputMode::Normal;
                            }
                            Ok(true) => {
                                self.collapsed_layout_groups.remove(&destination);
                                self.layout_selection =
                                    Some(LayoutSelectionAnchor::Item(item.clone()));
                                self.layout_sort = LayoutSort::Layout;
                                self.dirty = true;
                                self.input_mode = InputMode::Normal;
                                self.restore_layout_selection();
                                self.message = format!("moved {item} to [{destination}]");
                            }
                            Err(error) => {
                                picker.error = Some(format!(
                                    "Could not move {item} to [{destination}]: {error}. Layout unchanged."
                                ));
                                self.input_mode = InputMode::GroupPicker(picker);
                            }
                        }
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
                    .min(self.browser_row_count.saturating_sub(1));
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
        if self.active_pane == Pane::Browser {
            self.browser.select_rank(self.browser_selection);
            self.refresh_browser_projection();
        }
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

    fn half_page_active_selection(&mut self, direction: isize) {
        let amount = match self.active_pane {
            Pane::Browser => self.browser_capacity,
            Pane::Saved => self.saved_capacity,
            Pane::Details => self.details_capacity,
        }
        .max(2)
        .div_ceil(2) as isize;
        self.move_active_selection(direction.saturating_mul(amount));
    }

    fn move_active_horizontal_scroll(&mut self, delta: isize) {
        let scroll = match self.active_pane {
            Pane::Browser => &mut self.browser_horizontal_scroll,
            Pane::Saved => &mut self.saved_horizontal_scroll,
            Pane::Details => &mut self.details_horizontal_scroll,
        };
        *scroll = if delta.is_negative() {
            scroll.saturating_sub(delta.unsigned_abs().min(u16::MAX as usize) as u16)
        } else {
            scroll.saturating_add(delta.min(u16::MAX as isize) as u16)
        };
    }

    fn active_selection_boundary(&mut self, end: bool) {
        match self.active_pane {
            Pane::Browser => {
                self.browser_selection = if end {
                    self.browser_row_count.saturating_sub(1)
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
        if self.active_pane == Pane::Browser {
            self.browser.select_rank(self.browser_selection);
            self.refresh_browser_projection();
        }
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
        self.details_lines()
            .len()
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
                        self.browser_selection =
                            (self.browser_top + row).min(self.browser_row_count.saturating_sub(1));
                        self.browser.select_rank(self.browser_selection);
                        self.refresh_browser_projection();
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
        let Some(row) = self.selected_browser_tree_row() else {
            return vec!["No SDK declaration selected.".into()];
        };
        match &row.node {
            BrowserNode::Package(package) => vec![
                format!("Package: {package}"),
                "Source: detached SDK Snapshot package hierarchy".into(),
                "Enter toggles this package.".into(),
            ],
            BrowserNode::PackagePath {
                label,
                raw_packages,
                ..
            } => {
                let mut lines = vec![
                    format!("Package path segment: {label}"),
                    "Source: normalized detached SDK package path".into(),
                    "Enter toggles this path segment.".into(),
                ];
                lines.extend(
                    raw_packages
                        .iter()
                        .map(|package| format!("Exact raw package: {package}")),
                );
                lines
            }
            BrowserNode::Aggregate { identity, cpp_name } => vec![
                format!("Declaration: {cpp_name}"),
                format!(
                    "Identity: {:?} {}::{}",
                    identity.owner_kind, identity.package, identity.owner
                ),
                "Source: detached SDK Snapshot aggregate hierarchy".into(),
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
            BrowserNode::Property(property) => {
                let mut lines = vec![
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
                ];
                if let Some(target) = &property.target {
                    lines.push(format!("Exact inline target: {target}"));
                }
                if let Some(total) = self.selected_composed_offset() {
                    lines.push(format!(
                        "Selected path total: 0x{:X} + 0x{:X} = 0x{total:X}",
                        self.traversal.accumulated_offset(),
                        property.offset
                    ));
                }
                lines.extend([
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
                            "GObjects reflection in the detached SDK Snapshot"
                        }
                    ),
                    property
                        .boundary
                        .composition_block_reason()
                        .unwrap_or(
                            "Enter traverses this exact inline target; its child property offsets are added separately.",
                        )
                        .into(),
                ]);
                lines
            }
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
            BrowserNode::Enum {
                identity,
                display_name,
            } => vec![
                format!("Enum: {display_name}"),
                format!("Exact identity: {}::{}", identity.package, identity.name),
                "Enter toggles the captured variants.".into(),
            ],
            BrowserNode::EnumVariant {
                enumeration,
                raw_name,
                display_name,
                value,
            } => vec![
                format!("Enum variant: {display_name}"),
                format!("Raw variant spelling: {raw_name}"),
                format!("Signed captured value: {value}"),
                format!(
                    "Exact enum identity: {}::{}",
                    enumeration.package, enumeration.name
                ),
                "Enum variants are browse/search declarations and are not offset-composable."
                    .into(),
            ],
            BrowserNode::SearchResult { target, label } => vec![
                format!("Search result: {label}"),
                format!("Exact target: {target:?}"),
                "Enter clears search and reveals this exact declaration in context.".into(),
                "For an inline property, the result's -> target is the declaration Enter will traverse on the next press.".into(),
            ],
        }
    }

    fn begin_kind_filter(&mut self) {
        self.input_mode = InputMode::KindFilter(KindFilterState {
            draft: self.browser.kind_scope().clone(),
            highlighted: 0,
        });
    }

    fn handle_kind_filter_key(&mut self, code: KeyCode) {
        let InputMode::KindFilter(mut picker) = self.input_mode.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => self.input_mode = InputMode::Normal,
            KeyCode::Up => {
                picker.highlighted = picker.highlighted.saturating_sub(1);
                self.input_mode = InputMode::KindFilter(picker);
            }
            KeyCode::Down => {
                picker.highlighted =
                    (picker.highlighted + 1).min(DeclarationKind::ALL.len().saturating_sub(1));
                self.input_mode = InputMode::KindFilter(picker);
            }
            KeyCode::Char(' ') => {
                picker
                    .draft
                    .toggle(DeclarationKind::ALL[picker.highlighted]);
                self.input_mode = InputMode::KindFilter(picker);
            }
            KeyCode::Enter => {
                self.browser.set_kind_scope(picker.draft.clone());
                self.browser_top = 0;
                self.browser_selection = 0;
                self.refresh_browser_projection();
                self.message = if picker.draft.is_empty() {
                    "declaration kind filter hides all declarations".into()
                } else {
                    format!(
                        "declaration kinds: {}",
                        picker
                            .draft
                            .iter()
                            .map(|kind| format!("{kind:?}").to_ascii_lowercase())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                self.input_mode = InputMode::Normal;
            }
            _ => self.input_mode = InputMode::KindFilter(picker),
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
                    format!(
                        "Output item: {} {}{}",
                        SelectedOffsetLayout::output_kind(&name).label(),
                        name,
                        if self.manifest.layout.output_name(&name) == name {
                            String::new()
                        } else {
                            format!(" -> {}", self.manifest.layout.output_name(&name))
                        }
                    ),
                    if crate::selected_layout::is_locked_item(&name) {
                        "Lock: mandatory Core/Core Supporting identity; delete and rename are unavailable, movement and ordering remain enabled.".into()
                    } else if self.layout_item_required(&name) {
                        "Lock: required publication/dependency item; output rename is available, disable is unavailable.".into()
                    } else {
                        "Lock: caller-editable selected item.".into()
                    },
                    format!(
                        "Emission: {}",
                        if self.manifest.layout.is_enabled(&name) {
                            "enabled"
                        } else {
                            "disabled (omitted from generated output)"
                        }
                    ),
                    format!(
                        "Value: {}",
                        self.layout_item_value(&name).map_or_else(
                            || "resolved during publication".into(),
                            |value| format!("0x{value:X}")
                        )
                    ),
                    format!("Status: {}", self.layout_item_status(&name)),
                    format!("Offset source: {}", self.layout_item_source(&name)),
                    "e renames the emitted fn/const; x enables or disables optional output; m chooses a group; Space grabs for ordering.".into(),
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
                    || vec!["No runtime target selected for publication.".into()],
                    |line| {
                        vec![
                            line,
                            "Source: detached Runtime Publication Selection".into(),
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

    #[cfg(test)]
    fn handle_key(&mut self, code: KeyCode) {
        self.handle_key_event(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn handle_alias_key(&mut self, code: KeyCode) {
        let InputMode::Alias(mut editor) = self.input_mode.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.message = match editor.action {
                    AliasAction::Add(_) => "add cancelled; nothing was added".into(),
                    AliasAction::Rename(_) | AliasAction::RenameOutput(_) => {
                        "rename cancelled; layout unchanged".into()
                    }
                };
            }
            KeyCode::Backspace => {
                editor.buffer.pop();
                editor.edited = true;
                editor.error = self.alias_validation_error(&editor.buffer, &editor.action);
                self.input_mode = InputMode::Alias(editor);
            }
            KeyCode::Char(character) => {
                editor.buffer.push(character);
                editor.edited = true;
                editor.error = self.alias_validation_error(&editor.buffer, &editor.action);
                self.input_mode = InputMode::Alias(editor);
            }
            KeyCode::Enter => {
                editor.error = self.alias_validation_error(&editor.buffer, &editor.action);
                if editor.error.is_some() {
                    self.input_mode = InputMode::Alias(editor);
                    return;
                }
                match editor.action.clone() {
                    AliasAction::Add(path) => {
                        if let Err(error) = self.begin_add_group_picker(path, editor.buffer.clone())
                        {
                            editor.error = Some(format!(
                                "Cannot choose a Layout Group: {error}. Nothing was added."
                            ));
                            self.input_mode = InputMode::Alias(editor);
                        }
                    }
                    AliasAction::Rename(index) => {
                        match self.rename_saved(index, editor.buffer.clone()) {
                            Ok(()) => self.input_mode = InputMode::Normal,
                            Err(error) => {
                                editor.error = Some(format!("Could not rename: {error}"));
                                self.input_mode = InputMode::Alias(editor);
                            }
                        }
                    }
                    AliasAction::RenameOutput(item) => {
                        match self.rename_output(&item, editor.buffer.clone()) {
                            Ok(()) => self.input_mode = InputMode::Normal,
                            Err(error) => {
                                editor.error = Some(format!("Could not rename output: {error}"));
                                self.input_mode = InputMode::Alias(editor);
                            }
                        }
                    }
                }
            }
            _ => self.input_mode = InputMode::Alias(editor),
        }
    }

    fn handle_notice_key(&mut self, code: KeyCode) {
        if matches!(code, KeyCode::Enter | KeyCode::Esc) {
            self.input_mode = InputMode::Normal;
        }
    }

    fn handle_key_event(&mut self, key: KeyEvent) {
        if self.save_progress.is_some() {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.request_quit();
            return;
        }
        if matches!(self.input_mode, InputMode::Normal)
            && key.modifiers.contains(KeyModifiers::CONTROL)
        {
            match key.code {
                KeyCode::Char('d') => {
                    self.half_page_active_selection(1);
                    return;
                }
                KeyCode::Char('u') => {
                    self.half_page_active_selection(-1);
                    return;
                }
                _ => {}
            }
        }
        self.handle_key_at(key.code, Instant::now());
    }

    fn handle_key_at(&mut self, code: KeyCode, now: Instant) {
        if self.quit_confirmation {
            match code {
                KeyCode::Char('q') => self.should_quit = true,
                KeyCode::Esc => {
                    self.quit_confirmation = false;
                    self.message = "quit cancelled".into();
                }
                _ => {}
            }
            return;
        }
        if matches!(self.input_mode, InputMode::Search(_)) {
            self.handle_search_key(code, now);
            return;
        }
        if matches!(self.input_mode, InputMode::Alias(_)) {
            self.handle_alias_key(code);
            return;
        }
        if matches!(self.input_mode, InputMode::GroupPicker(_)) {
            self.handle_group_picker_key(code);
            return;
        }
        if matches!(self.input_mode, InputMode::KindFilter(_)) {
            self.handle_kind_filter_key(code);
            return;
        }
        if matches!(self.input_mode, InputMode::LayoutGrab(_)) {
            self.handle_layout_grab_key(code);
            return;
        }
        if matches!(self.input_mode, InputMode::Notice(_)) {
            self.handle_notice_key(code);
            return;
        }
        match &mut self.input_mode {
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
            InputMode::Search(_)
            | InputMode::Alias(_)
            | InputMode::GroupPicker(_)
            | InputMode::KindFilter(_)
            | InputMode::LayoutGrab(_)
            | InputMode::Notice(_) => {
                unreachable!("transient layout modes are handled before borrowing input state")
            }
        }
    }

    fn handle_search_key(&mut self, code: KeyCode, now: Instant) {
        let InputMode::Search(buffer) = &mut self.input_mode else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.search_pending_since = None;
                self.input_mode = InputMode::Normal;
            }
            KeyCode::Enter => {
                let query = buffer.clone();
                self.search_pending_since = None;
                self.input_mode = InputMode::Normal;
                self.apply_search(query);
            }
            KeyCode::Backspace => {
                if buffer.pop().is_some() {
                    self.search_pending_since = Some(now);
                }
            }
            KeyCode::Char(character) => {
                buffer.push(character);
                self.search_pending_since = Some(now);
            }
            _ => {}
        }
    }

    fn handle_normal_key(&mut self, code: KeyCode) {
        if self.vim_g_pending {
            self.vim_g_pending = false;
            if code == KeyCode::Char('g') {
                self.active_selection_boundary(false);
                return;
            }
        }
        match code {
            KeyCode::Tab => {
                self.active_pane = match self.active_pane {
                    Pane::Browser => Pane::Saved,
                    Pane::Saved => Pane::Details,
                    Pane::Details => Pane::Browser,
                }
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_active_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_active_selection(1),
            KeyCode::Left | KeyCode::Char('h') => self.move_active_horizontal_scroll(-4),
            KeyCode::Right | KeyCode::Char('l') => self.move_active_horizontal_scroll(4),
            KeyCode::PageUp => self.page_active_selection(-1),
            KeyCode::PageDown => self.page_active_selection(1),
            KeyCode::Home => self.active_selection_boundary(false),
            KeyCode::End => self.active_selection_boundary(true),
            KeyCode::Char('g') => {
                self.vim_g_pending = true;
                self.message = "g… press g again to jump to the first row".into();
            }
            KeyCode::Char('G') => self.active_selection_boundary(true),
            KeyCode::Char('/') => {
                self.search_pending_since = None;
                self.input_mode = InputMode::Search(self.search.clone());
            }
            KeyCode::Char('f') if self.active_pane == Pane::Browser => {
                self.begin_kind_filter();
            }
            KeyCode::Enter => {
                if self.active_pane == Pane::Browser {
                    let result = self.navigate_selected();
                    self.report(result);
                } else if self.active_pane == Pane::Saved && self.saved_view == SavedView::Layout {
                    self.toggle_selected_layout_group();
                }
            }
            KeyCode::Backspace => self.breadcrumb_back(),
            KeyCode::Char('a') => self.begin_add_alias(),
            KeyCode::Char('e') => {
                if matches!(self.selected_layout_row(), Some(LayoutRow::Group { .. })) {
                    self.begin_group_name_input(true);
                } else if let Some(index) = self.selected_saved_index() {
                    self.begin_alias_editor(
                        self.manifest.reflection[index].name.clone(),
                        AliasAction::Rename(index),
                    );
                } else if let Some(LayoutRow::Item { name, .. }) = self.selected_layout_row()
                    && !crate::selected_layout::is_locked_item(&name)
                {
                    self.begin_alias_editor(
                        self.manifest.layout.output_name(&name).to_owned(),
                        AliasAction::RenameOutput(name),
                    );
                }
            }
            KeyCode::Char('x')
                if self.active_pane == Pane::Saved && self.saved_view == SavedView::Layout =>
            {
                let result = self.toggle_selected_output();
                self.report(result);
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
                let action = if self.runtime_selection_mode {
                    SaveAction::Stop
                } else {
                    SaveAction::Only
                };
                self.begin_save_action(action);
            }
            KeyCode::Char('X') => {
                let action = if self.runtime_selection_mode {
                    SaveAction::Publish
                } else {
                    SaveAction::Generate
                };
                self.begin_save_action(action);
            }
            KeyCode::Char('R') => {
                if self.runtime_selection_mode {
                    self.begin_save_action(SaveAction::Recapture);
                } else {
                    self.show_notice(
                        "Recapture unavailable",
                        "This Offset Generator is detached and has no live-capture configuration. Close it and run: dumper run --semantic-discovery --pattern-catalog <PATH> --selections <PATH> --output <DIR>.",
                    );
                }
            }
            KeyCode::Char('t') => {
                if let Some(target) = self.selected_target() {
                    let result = self.toggle_runtime_target(target);
                    self.report(result);
                } else if self.selected_compatibility() {
                    self.toggle_local_player_compatibility();
                }
            }
            KeyCode::Char('q') | KeyCode::Esc => self.request_quit(),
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
    run_with_presentation_and_scope(
        index,
        presentation,
        KindScope::all(),
        manifest,
        manifest_path,
        output_path,
        migrated_from_schema,
    )
}

pub fn run_with_presentation_and_scope(
    index: SdkSnapshot,
    presentation: CanonicalDisplayProjection,
    kind_scope: KindScope,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    output_path: PathBuf,
    migrated_from_schema: Option<u32>,
) -> anyhow::Result<()> {
    tracing::info!(stage = "Indexing", "Offset Generator startup");
    let mut state = TuiState::new_with_presentation_and_scope(
        index,
        presentation,
        kind_scope,
        manifest,
        manifest_path,
        output_path,
    );
    tracing::info!(stage = "Ready", "Offset Generator startup");
    let mut terminal = TerminalSession::enter()?;
    state.apply_migration_notice(migrated_from_schema);
    while !state.should_quit {
        terminal.terminal.draw(|frame| draw(frame, &mut state))?;
        if state.advance_save_progress() {
            continue;
        }
        let timeout = state.search_debounce_remaining(Instant::now());
        match read_tui_event(timeout, "read Offset Generator input")? {
            Some(Event::Key(key)) if key.kind == KeyEventKind::Press => state.handle_key_event(key),
            Some(Event::Mouse(mouse)) => state.handle_mouse(mouse),
            Some(_) => {}
            None => {
                state.apply_pending_search(Instant::now());
            }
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
        if state.advance_save_progress() {
            continue;
        }
        let timeout = state.search_debounce_remaining(Instant::now());
        match read_tui_event(timeout, "read Runtime Publication Selection input")? {
            Some(Event::Key(key)) if key.kind == KeyEventKind::Press => state.handle_key_event(key),
            Some(Event::Mouse(mouse)) => state.handle_mouse(mouse),
            Some(_) => {}
            None => {
                state.apply_pending_search(Instant::now());
            }
        }
    }
    state.exit_action.context(
        "Runtime Publication Selection quit without saving; the enriched SDK remains available and no runtime attachment was open",
    )
}

fn read_tui_event(
    timeout: Option<Duration>,
    context: &'static str,
) -> anyhow::Result<Option<Event>> {
    if let Some(timeout) = timeout
        && !event::poll(timeout).context("poll TUI input")?
    {
        return Ok(None);
    }
    event::read().context(context).map(Some)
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
            Constraint::Length(5),
            Constraint::Min(5),
            Constraint::Length(7),
        ])
        .split(frame.area());
    let breadcrumbs = state.traversal.breadcrumbs().collect::<Vec<_>>();
    let breadcrumb = if breadcrumbs.is_empty() {
        "all SDK declarations".into()
    } else {
        breadcrumbs
            .iter()
            .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
            .collect::<Vec<_>>()
            .join(" -> ")
    };
    let selected_total = state
        .selected_composed_offset()
        .map(|offset| format!("0x{offset:X}"))
        .unwrap_or_else(|| "-".into());
    frame.render_widget(
        Paragraph::new(format!(
            "TslGame: DETACHED · availability: not probed · Recapture: {}\nCapture: {} · Build: {} · Authority: {}\nSearch: {}  Path: {}  accumulated: 0x{:X}  selected path total: {selected_total}  SDK sort: {:?}",
            if state.runtime_selection_mode { "R" } else { "unavailable" },
            state.index.provenance.capture_id.as_str(),
            state.index.provenance.build.game_version,
            state.index.authority_model.label(),
            state.search,
            breadcrumb,
            state.traversal.accumulated_offset(),
            state.browser_sort
        ))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Offset Generator"),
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
    state.refresh_browser_projection();
    draw_browser(frame, panes[0], state);
    draw_saved(frame, right[0], state);
    draw_details(frame, right[1], state);
    let input = match &state.input_mode {
        InputMode::Normal => String::new(),
        InputMode::Search(value) => format!("search> {value}"),
        InputMode::Alias(editor) => format!("alias> {}", editor.buffer),
        InputMode::GroupName { buffer, .. } => format!("group> {buffer}"),
        InputMode::GroupPicker(picker) => format!("group filter> {}", picker.filter),
        InputMode::KindFilter(picker) => {
            format!("kind filter> {} selected", picker.draft.iter().count())
        }
        InputMode::LayoutGrab(grab) => match &grab.anchor {
            LayoutSelectionAnchor::Group(name) => format!("GRABBED Layout Group [{name}]"),
            LayoutSelectionAnchor::Item(item) => format!("GRABBED item {item}"),
        },
        InputMode::Notice(_) => "notice> Enter/Esc close".into(),
    };
    frame.render_widget(
        Paragraph::new(format!(
            "Tab panes  j/k or ↑/↓ move  gg/G first/last  h/l or ←/→ pan  Ctrl-u/d page  / search  Enter expand\na add  n group  e rename  x toggle  d remove  m group  Space grab  o sort  O apply  v view\nt target/compat  Backspace path up  s save  X save+generate/publish  R recapture  q/Esc/Ctrl-C quit\n{}\n{}",
            input, state.message
        ))
        .wrap(Wrap { trim: true })
        .block(Block::default().borders(Borders::ALL).title("Actions")),
        areas[2],
    );
    if let Some(progress) = state.save_progress {
        draw_save_progress(frame, progress);
    } else if state.quit_confirmation {
        draw_quit_confirmation(frame);
    } else {
        match &state.input_mode {
            InputMode::Search(buffer) => {
                draw_search_dialog(frame, buffer, state.search_pending_since.is_some());
            }
            InputMode::Alias(editor) => draw_alias_dialog(frame, editor),
            InputMode::GroupPicker(picker) => draw_group_picker(frame, picker, state),
            InputMode::KindFilter(picker) => draw_kind_filter(frame, picker),
            InputMode::Notice(notice) => draw_notice(frame, notice),
            InputMode::Normal | InputMode::GroupName { .. } | InputMode::LayoutGrab(_) => {}
        }
    }
}

fn draw_save_progress(frame: &mut ratatui::Frame<'_>, progress: SaveProgress) {
    let area = centered_rect(60, 24, frame.area());
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow))
        .title(progress.action.title());
    let inner = block.inner(area);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(inner);
    let percent = (progress.ratio() * 100.0).round() as u16;
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(progress.stage()).style(Style::default().fg(Color::White)),
        rows[0],
    );
    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(Color::Cyan).bg(Color::DarkGray))
            .ratio(progress.ratio())
            .label(format!("{percent}%")),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new(progress.action.attachment_note())
            .style(Style::default().fg(Color::Gray))
            .wrap(Wrap { trim: false }),
        rows[2],
    );
}

fn draw_quit_confirmation(frame: &mut ratatui::Frame<'_>) {
    let area = centered_rect(56, 22, frame.area());
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new("Unsaved changes will be discarded.\n\nq discard and quit · Esc cancel")
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Yellow))
                    .title("Quit without saving?"),
            ),
        area,
    );
}

fn draw_kind_filter(frame: &mut ratatui::Frame<'_>, picker: &KindFilterState) {
    let area = centered_rect(48, 42, frame.area());
    let lines = DeclarationKind::ALL
        .into_iter()
        .enumerate()
        .map(|(index, kind)| {
            let selected = picker.draft.contains(kind);
            let cursor = if index == picker.highlighted {
                ">"
            } else {
                " "
            };
            format!(
                "{cursor} [{}] {}",
                if selected { "x" } else { " " },
                format!("{kind:?}").to_ascii_lowercase()
            )
        })
        .chain(std::iter::once(String::new()))
        .chain(std::iter::once(
            "Space toggle · Enter apply · Esc cancel".into(),
        ))
        .collect::<Vec<_>>();
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines.join("\n")).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title("Declaration kinds"),
        ),
        area,
    );
}

fn draw_search_dialog(frame: &mut ratatui::Frame<'_>, buffer: &str, pending: bool) {
    let area = centered_rect(78, 50, frame.area());
    let status = if pending {
        "Waiting for 100 ms of idle time…"
    } else {
        "Results are up to date."
    };
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(format!(
            "Query (plain text or field:value)\n{buffer}\n\nFields: package:  owner:  property:  type:  target:  kind:\nExample: property:fov\nExample: owner:PlayerCameraManager property:6335449dc4\nExample: package:Engine target:3fa18c2864\n\n{status}\nResults update after 100 ms idle.\nAfter close: j/k selects · Enter reveals · Enter again traverses an inline target.\nEnter apply now · Esc close · Backspace edit"
        ))
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title("Search SDK declarations"),
        ),
        area,
    );
}

fn draw_alias_dialog(frame: &mut ratatui::Frame<'_>, editor: &AliasEditorState) {
    let area = centered_rect(68, 38, frame.area());
    let title = match &editor.action {
        AliasAction::Add(_) => "Add selected offset alias · Step 1 of 2",
        AliasAction::Rename(_) => "Rename selected offset alias",
        AliasAction::RenameOutput(item) => match SelectedOffsetLayout::output_kind(item) {
            crate::selected_layout::SelectedOutputKind::Function => "Rename generated function",
            crate::selected_layout::SelectedOutputKind::Const => "Rename generated constant",
        },
    };
    let border_color = if editor.error.is_some() {
        Color::Red
    } else {
        Color::Yellow
    };
    let feedback = if let Some(error) = &editor.error {
        Line::from(Span::styled(
            format!("Error: {error}"),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ))
    } else if editor.edited {
        Line::from(Span::styled(
            match editor.action {
                AliasAction::RenameOutput(_) => "Ready: output name is valid and unique.",
                AliasAction::Add(_) | AliasAction::Rename(_) => "Ready: alias is valid and unique.",
            },
            Style::default().fg(Color::Green),
        ))
    } else {
        Line::from(Span::styled(
            match &editor.action {
                AliasAction::RenameOutput(item)
                    if SelectedOffsetLayout::output_kind(item)
                        == crate::selected_layout::SelectedOutputKind::Function =>
                {
                    "Use a Rust function identifier; the output name must be unique."
                }
                _ => "Use SCREAMING_SNAKE_CASE; the output name must be unique.",
            },
            Style::default().fg(Color::Gray),
        ))
    };
    let controls = match (&editor.action, editor.error.is_some()) {
        (AliasAction::Add(_), true) => "Enter unavailable · Esc cancel entire add · Backspace edit",
        (AliasAction::Add(_), false) => {
            "Enter choose group · Esc cancel entire add · Backspace edit"
        }
        (AliasAction::Rename(_) | AliasAction::RenameOutput(_), true) => {
            "Enter unavailable · Esc cancel · Backspace edit"
        }
        (AliasAction::Rename(_) | AliasAction::RenameOutput(_), false) => {
            "Enter accept · Esc cancel · Backspace edit"
        }
    };
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from("Alias"),
            Line::from(editor.buffer.clone()),
            Line::from(""),
            feedback,
            Line::from(""),
            Line::from(controls),
        ])
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color))
                .title(title),
        ),
        area,
    );
}

fn draw_group_picker(frame: &mut ratatui::Frame<'_>, picker: &GroupPickerState, state: &TuiState) {
    let area = centered_rect(70, 64, frame.area());
    frame.render_widget(Clear, area);
    let destinations = state.picker_destinations(picker);
    let border_color = if picker.error.is_some() {
        Color::Red
    } else {
        Color::Yellow
    };
    let title = match &picker.action {
        GroupPickerAction::Add { alias, .. } => {
            format!("Add {alias} · Step 2 of 2 · Choose Layout Group")
        }
        GroupPickerAction::Move { item, .. } => format!("Move {item} to Layout Group"),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(3),
            Constraint::Length(4),
        ])
        .split(inner);
    frame.render_widget(
        Paragraph::new(format!("Destination filter: {}", picker.filter)),
        sections[0],
    );
    let capacity = sections[1].height.max(1) as usize;
    let start = picker
        .highlighted
        .saturating_add(1)
        .saturating_sub(capacity);
    let mut items = destinations
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .map(|(index, group)| {
            let annotation = if picker.action.current_group() == Some(group.as_str()) {
                "  [current]"
            } else if matches!(&picker.action, GroupPickerAction::Add { .. })
                && group == UNASSIGNED_GROUP
            {
                "  [no named group; blocks generation]"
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
            ListItem::new(Line::from(Span::styled(
                format!("{group}{annotation}"),
                style,
            )))
        })
        .collect::<Vec<_>>();
    if items.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "No matching Layout Groups",
            Style::default().fg(Color::Red),
        ))));
    }
    frame.render_widget(List::new(items), sections[1]);
    let feedback = if let Some(error) = &picker.error {
        Line::from(Span::styled(
            format!("Error: {error}"),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ))
    } else if matches!(&picker.action, GroupPickerAction::Add { .. }) {
        Line::from("Unassigned means no named group and blocks generation.")
    } else {
        Line::from("Selecting the current group leaves the layout unchanged.")
    };
    frame.render_widget(
        Paragraph::new(vec![
            feedback,
            Line::from("↑/↓ choose · type filter · Enter commit · Esc cancel"),
        ])
        .wrap(Wrap { trim: false }),
        sections[2],
    );
}

fn draw_notice(frame: &mut ratatui::Frame<'_>, notice: &NoticeState) {
    let area = centered_rect(64, 30, frame.area());
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                notice.message.clone(),
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from("Enter or Esc to close"),
        ])
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Red))
                .title(notice.title.clone()),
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
    let items = state
        .filtered_rows
        .iter()
        .enumerate()
        .take(capacity)
        .filter_map(|(local_index, row_index)| {
            let row = state.browser_rows.get(*row_index)?;
            let visible_index = state.browser_top + local_index;
            let mut style = Style::default();
            if visible_index == state.browser_selection {
                style = style.bg(Color::Blue).add_modifier(Modifier::BOLD);
            }
            let indent = "  ".repeat(row.depth as usize);
            let text = match &row.node {
                BrowserNode::PackagePath {
                    identity, label, ..
                } => format!(
                    "{indent}{} {label}",
                    if state.browser.is_expanded(identity) {
                        "▾"
                    } else {
                        "▸"
                    }
                ),
                BrowserNode::Package(package) => {
                    let expanded = state
                        .browser
                        .is_expanded(&BrowserIdentity::ExactPackage(package.clone()));
                    format!(
                        "{indent}{} package {package}",
                        if expanded { "▾" } else { "▸" }
                    )
                }
                BrowserNode::Aggregate { identity, cpp_name } => {
                    let expanded = state
                        .browser
                        .is_expanded(&BrowserIdentity::Aggregate(identity.clone()));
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
                    let expanded =
                        state
                            .browser
                            .is_expanded(&BrowserIdentity::DeclarationSection {
                                browsed: browsed.clone(),
                                owner: owner.clone(),
                            });
                    let label = if *inheritance_distance == 0 {
                        "Declared here".into()
                    } else {
                        format!("Inherited from {owner}")
                    };
                    format!("{indent}{} {label}", if expanded { "▾" } else { "▸" })
                }
                BrowserNode::Property(property) => {
                    let target = property
                        .target
                        .as_ref()
                        .map(|target| format!("  -> {target}"))
                        .unwrap_or_default();
                    format!(
                        "{indent}• property {} : {}  +0x{:X}  size 0x{:X}  {:?}{target}",
                        property.display_name,
                        property.cpp_type,
                        property.offset,
                        property.size,
                        property.boundary
                    )
                }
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
                BrowserNode::Enum {
                    identity,
                    display_name,
                } => format!(
                    "{indent}{} enum {display_name}",
                    if state
                        .browser
                        .is_expanded(&BrowserIdentity::Enum(identity.clone()))
                    {
                        "▾"
                    } else {
                        "▸"
                    }
                ),
                BrowserNode::EnumVariant { display_name, .. } => {
                    format!("{indent}• variant {display_name}")
                }
                BrowserNode::SearchResult { label, .. } => {
                    format!("{indent}⌕ {label}")
                }
            };
            Some(ListItem::new(Line::from(Span::styled(
                horizontal_slice(text, state.browser_horizontal_scroll),
                style,
            ))))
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
                .title(if state.search.trim().is_empty() {
                    format!("SDK declaration tree · {:?}", state.browser_sort)
                } else {
                    format!(
                        "Declaration Search Results ({}) · {:?}",
                        state.browser_row_count, state.browser_sort
                    )
                }),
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
                        .map_or_else(|| "-".into(), |value| format!("0x{value:X}"));
                    let output_name = state.manifest.layout.output_name(&name);
                    let display_name = if output_name == name {
                        name.clone()
                    } else {
                        format!("{name} -> {output_name}")
                    };
                    let enabled = state.manifest.layout.is_enabled(&name);
                    let availability = if state.layout_item_required(&name) {
                        "locked"
                    } else {
                        "optional"
                    };
                    (
                        format!(
                            "  {display_name} | [{}] {} | {availability} | {value} | {} | {}",
                            if enabled { "x" } else { " " },
                            SelectedOffsetLayout::output_kind(&name).label(),
                            state.layout_item_status(&name),
                            state.layout_item_source(&name)
                        ),
                        if enabled {
                            Color::White
                        } else {
                            Color::DarkGray
                        },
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
            ListItem::new(Line::from(Span::styled(
                horizontal_slice(line, state.saved_horizontal_scroll),
                style,
            )))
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
            .scroll((state.details_scroll, state.details_horizontal_scroll))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(border))
                    .title("Details · value, status, and offset source"),
            ),
        area,
    );
}

fn ensure_index_visible(index: usize, capacity: usize, top: &mut usize) {
    let capacity = capacity.max(1);
    if index < *top {
        *top = index;
    } else if index >= top.saturating_add(capacity) {
        *top = index.saturating_add(1).saturating_sub(capacity);
    }
}

fn horizontal_slice(value: String, offset: u16) -> String {
    value.chars().skip(offset as usize).collect()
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
        AggregateKind, BoundaryKind, NormalizedType, SdkAggregate, SdkAuthorityModel, SdkEnum,
        SdkPackage, SdkProperty,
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
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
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

    fn eager_fixture() -> SdkSnapshot {
        let mut snapshot = fixture();
        let gnames = snapshot
            .bootstrap_discoveries
            .iter_mut()
            .find_map(|record| match record {
                crate::sdk_snapshot::BootstrapDiscoveryRecord::GNames(evidence) => {
                    match &mut evidence.outcome {
                        crate::sdk_snapshot::DiscoveryOutcome::Unique { value } => Some(value),
                        _ => None,
                    }
                }
                _ => None,
            })
            .unwrap();
        gnames.root_pointer_dereferences = 1;
        gnames.inner_storage_rva = Some(gnames.storage_rva - 0x20);
        gnames.inner_resume_operation = Some(2);
        snapshot.runtime_request = RuntimeDiscoveryRequest::all_supported();
        for discovery in crate::runtime_selection::RuntimeDiscoveryTargetId::ALL
            .into_iter()
            .flat_map(crate::runtime_selection::RuntimeDiscoveryTargetId::required_discoveries)
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            if snapshot
                .runtime_discoveries
                .iter()
                .all(|record| record.id != discovery)
            {
                snapshot.runtime_discoveries.push(
                    crate::capture_profile::unsupported_optional_record(
                        discovery,
                        snapshot.provenance.build.clone(),
                        snapshot.provenance.capture_id.clone(),
                        "TUI fixture retained a typed eager omission",
                    ),
                );
            }
        }
        snapshot.runtime_target_outcomes = crate::live_capture::build_target_outcomes(&snapshot);
        snapshot.verify_eager_runtime_accounting().unwrap();
        snapshot
    }

    #[test]
    fn pinned_tui_uses_canonical_primary_labels_raw_searchable_identity_and_explicit_capabilities()
    {
        let mut index = fixture();
        let binding = crate::pinned_sdk::reviewed_index_authority_binding();
        index.authority_model = SdkAuthorityModel::ReviewedBuildPinned {
            binding: binding.clone(),
        };
        index.provenance.build.game_version = "build-pinned-6A6366E0".into();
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
            BrowserNode::SearchResult {
                target: BrowserIdentity::Property { name, .. },
                ..
            } if name == "Location"
        )));
        state.set_search("raw:location".into());
        assert!(state.filtered_rows.iter().any(|index| matches!(
            &state.browser_rows[*index].node,
            BrowserNode::SearchResult { label, .. } if label.contains("CanonicalLocation")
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
        assert_eq!(state.traversal.accumulated_offset(), 0x20);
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
    fn inline_navigation_exposes_the_exact_target_and_each_composed_offset() {
        let mut state = state();
        select(&mut state, "Location");

        let details = state.browser_details_lines().join("\n");
        assert!(details.contains("Exact inline target: struct Core::Vector"));
        assert!(details.contains("Selected path total: 0x0 + 0x20 = 0x20"));
        assert!(details.contains("child property offsets are added separately"));
        assert_eq!(state.selected_composed_offset(), Some(0x20));

        state.navigate_selected().unwrap();
        select(&mut state, "X");

        let nested_details = state.browser_details_lines().join("\n");
        assert!(nested_details.contains("Selected path total: 0x20 + 0x8 = 0x28"));
        assert_eq!(state.selected_composed_offset(), Some(0x28));
        assert!(rendered(&mut state).contains("selected path total: 0x28"));
    }

    #[test]
    fn search_reveal_explains_the_second_enter_for_inline_traversal() {
        let mut state = state();
        state.set_search("owner:actor property:location".into());

        state.navigate_selected().unwrap();

        assert!(state.search.is_empty());
        assert!(state.message.contains("-> struct Core::Vector"));
        assert!(state.message.contains("Enter again traverses +0x20"));
    }

    #[test]
    fn enum_navigation_and_back_leave_composition_manifest_and_dirty_state_unchanged() {
        let mut snapshot = fixture();
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .enums
            .push(SdkEnum {
                package: "Engine".into(),
                name: "EMode".into(),
                cpp_name: "EMode".into(),
                variants: vec![("Idle".into(), 0), ("Running".into(), 1)],
            });
        snapshot.packages.get_mut("Engine").unwrap().classes[0]
            .properties
            .push(SdkProperty {
                name: "Mode".into(),
                property_class: "EnumProperty".into(),
                cpp_type: "EMode".into(),
                offset: 0x40,
                element_size: 1,
                array_dim: 1,
                size: 1,
                flags: 0,
                bool_mask: None,
                normalized_type: NormalizedType {
                    boundary: BoundaryKind::Scalar,
                    target: None,
                },
            });
        snapshot.populate_test_declaration_relationships();
        snapshot.populate_test_enum_references();
        snapshot.verify().unwrap();
        let mut state = TuiState::new(
            snapshot,
            SelectionManifest::default(),
            "manifest.toml".into(),
            "offsets.rs".into(),
        );
        select(&mut state, "Mode");
        state.browser.select_rank(state.browser_selection);
        let property = state.browser.selected_identity().cloned();
        let manifest = state.manifest.clone();

        state.navigate_selected().unwrap();
        assert!(matches!(
            state.browser.selected_identity(),
            Some(BrowserIdentity::Enum(identity)) if identity.name == "EMode"
        ));
        assert!(state.traversal.is_empty());
        assert_eq!(state.traversal.accumulated_offset(), 0);
        assert_eq!(state.manifest, manifest);
        assert!(!state.dirty);

        state.breadcrumb_back();
        assert_eq!(state.browser.selected_identity(), property.as_ref());
        assert!(state.traversal.is_empty());
        assert_eq!(state.traversal.accumulated_offset(), 0);
    }

    #[test]
    fn alias_rename_dialog_is_visible_and_enter_commits() {
        let mut state = state();
        select(&mut state, "Location");
        state.add_selected_with_alias("LOCATION".into()).unwrap();
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "LOCATION"),
        );

        state.handle_key(KeyCode::Char('e'));
        let dialog = rendered(&mut state);
        assert!(dialog.contains("Rename selected offset alias"));
        assert!(dialog.contains("Enter accept"));
        assert!(dialog.contains("LOCATION"));

        for _ in 0.."LOCATION".len() {
            state.handle_key(KeyCode::Backspace);
        }
        for character in "ACTOR_LOCATION".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);

        assert!(matches!(state.input_mode, InputMode::Normal));
        assert_eq!(state.manifest.reflection[0].name, "ACTOR_LOCATION");
        assert!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .any(|group| group.items.iter().any(|item| item == "ACTOR_LOCATION"))
        );
        assert!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .all(|group| group.items.iter().all(|item| item != "LOCATION"))
        );
    }

    #[test]
    fn add_alias_dialog_validates_live_and_preserves_the_draft() {
        let mut state = state();
        select(&mut state, "Location");
        state.add_selected_with_alias("LOCATION".into()).unwrap();
        let committed = state.manifest.clone();

        state.handle_key(KeyCode::Char('a'));

        let duplicate = rendered(&mut state);
        assert!(duplicate.contains("Add selected offset alias · Step 1 of 2"));
        assert!(duplicate.contains("alias 'LOCATION' is already saved"));
        assert!(duplicate.contains("Enter unavailable"));

        state.handle_key(KeyCode::Char('x'));
        let invalid = rendered(&mut state);
        assert!(invalid.contains("LOCATIONx"));
        assert!(invalid.contains("alias must match"));
        assert_eq!(state.manifest, committed);

        state.handle_key(KeyCode::Enter);
        assert!(matches!(state.input_mode, InputMode::Alias(_)));
        assert_eq!(state.manifest, committed);

        state.handle_key(KeyCode::Backspace);
        state.handle_key(KeyCode::Char('2'));
        let valid = rendered(&mut state);
        assert!(valid.contains("Ready: alias is valid and unique"));
        assert!(valid.contains("Enter choose group"));

        state.handle_key(KeyCode::Enter);
        assert!(matches!(state.input_mode, InputMode::GroupPicker(_)));
        assert!(rendered(&mut state).contains("Step 2 of 2"));
        assert_eq!(state.manifest, committed);
    }

    #[test]
    fn add_flow_commits_alias_and_named_group_as_one_transaction() {
        let mut state = state();
        state.manifest.layout.add_group("World".into()).unwrap();
        select(&mut state, "Location");
        let before = state.manifest.clone();
        state.dirty = false;

        state.handle_key(KeyCode::Char('a'));
        state.handle_key(KeyCode::Enter);

        let picker = rendered(&mut state);
        assert!(picker.contains("Add LOCATION · Step 2 of 2 · Choose Layout Group"));
        assert!(picker.contains("Unassigned"));
        assert!(picker.contains("blocks generation"));
        assert_eq!(state.manifest, before);
        assert!(!state.dirty);

        state.handle_key(KeyCode::Char('w'));
        state.handle_key(KeyCode::Enter);

        assert!(matches!(state.input_mode, InputMode::Normal));
        assert_eq!(state.manifest.reflection.len(), 1);
        assert!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "World")
                .unwrap()
                .items
                .contains(&"LOCATION".into())
        );
        assert!(
            !state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == UNASSIGNED_GROUP)
                .unwrap()
                .items
                .contains(&"LOCATION".into())
        );
        assert_eq!(state.message, "added LOCATION to [World]");
        assert!(state.dirty);
    }

    #[test]
    fn add_flow_can_explicitly_choose_unassigned_and_explains_the_consequence() {
        let mut state = state();
        select(&mut state, "Location");

        state.handle_key(KeyCode::Char('a'));
        state.handle_key(KeyCode::Enter);
        state.handle_key(KeyCode::Enter);

        assert!(matches!(state.input_mode, InputMode::Normal));
        assert!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == UNASSIGNED_GROUP)
                .unwrap()
                .items
                .contains(&"LOCATION".into())
        );
        assert!(state.message.contains("generation remains blocked"));
    }

    #[test]
    fn cancelling_add_at_either_step_leaves_the_manifest_unchanged() {
        let mut state = state();
        select(&mut state, "Location");
        let before = state.manifest.clone();
        state.dirty = false;

        state.handle_key(KeyCode::Char('a'));
        state.handle_key(KeyCode::Esc);

        assert!(matches!(state.input_mode, InputMode::Normal));
        assert_eq!(state.manifest, before);
        assert!(!state.dirty);
        assert_eq!(state.message, "add cancelled; nothing was added");

        state.handle_key(KeyCode::Char('a'));
        state.handle_key(KeyCode::Enter);
        state.handle_key(KeyCode::Esc);

        assert!(matches!(state.input_mode, InputMode::Normal));
        assert_eq!(state.manifest, before);
        assert!(!state.dirty);
        assert_eq!(
            state.message,
            "add of LOCATION cancelled; nothing was added"
        );
    }

    #[test]
    fn group_picker_keeps_a_failed_filter_visible_with_an_inline_reason() {
        let mut state = state();
        select(&mut state, "Location");
        let before = state.manifest.clone();

        state.handle_key(KeyCode::Char('a'));
        state.handle_key(KeyCode::Enter);
        state.handle_key(KeyCode::Char('z'));
        state.handle_key(KeyCode::Enter);

        let failed = rendered(&mut state);
        assert!(failed.contains("No matching Layout Groups"));
        assert!(failed.contains("No Layout Group matches 'z'"));
        assert!(failed.contains("group filter> z"));
        assert!(matches!(state.input_mode, InputMode::GroupPicker(_)));
        assert_eq!(state.manifest, before);
    }

    #[test]
    fn add_without_a_property_opens_an_actionable_notice() {
        let mut state = state();
        let before = state.manifest.clone();

        state.handle_key(KeyCode::Char('a'));

        let notice = rendered(&mut state);
        assert!(notice.contains("Unable to add selected offset"));
        assert!(notice.contains("Select an SDK property row in the Browser"));
        assert!(notice.contains("Enter or Esc to close"));
        assert_eq!(state.manifest, before);

        state.handle_key(KeyCode::Enter);
        assert!(matches!(state.input_mode, InputMode::Normal));
    }

    #[test]
    fn failed_group_commit_is_atomic() {
        let mut state = state();
        select(&mut state, "Location");
        let path = state.active_path().unwrap();
        let before = state.manifest.clone();

        let error = state
            .add_path_with_alias_to_group(path, "LOCATION".into(), "Missing Group")
            .unwrap_err();

        assert!(error.to_string().contains("does not exist"));
        assert_eq!(state.manifest, before);
        assert!(!state.dirty);
    }

    #[test]
    fn search_dialog_buffers_typing_until_the_query_is_applied() {
        let mut state = state();

        state.handle_key(KeyCode::Char('/'));
        for character in "location".chars() {
            state.handle_key(KeyCode::Char(character));
        }

        assert_eq!(state.search, "");
        let dialog = rendered(&mut state);
        assert!(dialog.contains("Search SDK declarations"));
        assert!(dialog.contains("location"));
        assert!(dialog.contains("property:fov"));
        assert!(dialog.contains("owner:PlayerCameraManager property:6335449dc4"));
        assert!(dialog.contains("target:3fa18c2864"));
        assert!(dialog.contains("Enter reveals · Enter again traverses"));
        assert!(dialog.contains("Enter apply now"));

        state.handle_key(KeyCode::Enter);

        assert_eq!(state.search, "location");
        assert!(matches!(state.input_mode, InputMode::Normal));
    }

    #[test]
    fn declaration_kind_popup_applies_atomically_and_escape_discards_the_draft() {
        let mut state = state();
        let snapshot_before = (*state.index).clone();
        let manifest_before = state.manifest.clone();

        state.handle_key(KeyCode::Char('f'));
        assert!(rendered(&mut state).contains("Declaration kinds"));
        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::Esc);
        assert!(state.browser.kind_scope().is_all());

        state.handle_key(KeyCode::Char('f'));
        state.handle_key(KeyCode::Char(' '));
        state.handle_key(KeyCode::Enter);
        assert!(!state.browser.kind_scope().contains(DeclarationKind::Class));
        assert!(state.browser.kind_scope().contains(DeclarationKind::Struct));
        assert_eq!(*state.index, snapshot_before);
        assert_eq!(state.manifest, manifest_before);
        assert!(!state.dirty);
    }

    #[test]
    fn search_dialog_applies_after_debounce_and_discards_only_pending_edits_on_escape() {
        let mut state = state();
        let typed_at = Instant::now();

        state.handle_key_at(KeyCode::Char('/'), typed_at);
        for character in "location".chars() {
            state.handle_key_at(KeyCode::Char(character), typed_at);
        }

        assert_eq!(
            state.search_debounce_remaining(typed_at),
            Some(SEARCH_DEBOUNCE)
        );
        assert!(!state.apply_pending_search(typed_at + SEARCH_DEBOUNCE - Duration::from_millis(1)));
        assert_eq!(state.search, "");
        assert!(state.apply_pending_search(typed_at + SEARCH_DEBOUNCE));
        assert_eq!(state.search, "location");
        assert!(matches!(state.input_mode, InputMode::Search(_)));

        state.handle_key_at(
            KeyCode::Char('x'),
            typed_at + SEARCH_DEBOUNCE + Duration::from_millis(1),
        );
        state.handle_key_at(
            KeyCode::Esc,
            typed_at + SEARCH_DEBOUNCE + Duration::from_millis(1),
        );

        assert_eq!(state.search, "location");
        assert!(matches!(state.input_mode, InputMode::Normal));
        assert_eq!(state.search_pending_since, None);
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
        assert_eq!(state.browser_row_count, 1);
        assert!(state.browser_rows.iter().any(|row| {
            matches!(
                &row.node,
                BrowserNode::SearchResult {
                    target: BrowserIdentity::Property { name, .. },
                    ..
                } if name == "Location"
            )
        }));
        state.dirty = true;
        state.request_quit();
        assert!(state.quit_confirmation);
        assert!(!state.should_quit);
        assert!(rendered(&mut state).contains("Quit without saving?"));
        state.request_quit();
        assert!(state.should_quit);
    }

    #[test]
    fn normal_mode_supports_vim_vertical_boundaries_and_clean_escape_quit() {
        let mut state = state();
        state.set_search("kind:property".into());
        assert!(state.browser_row_count > 1);

        state.handle_key(KeyCode::Char('j'));
        assert_eq!(state.browser_selection, 1);
        state.handle_key(KeyCode::Char('k'));
        assert_eq!(state.browser_selection, 0);

        state.handle_key(KeyCode::Char('G'));
        assert_eq!(state.browser_selection, state.browser_row_count - 1);
        state.handle_key(KeyCode::Char('g'));
        state.handle_key(KeyCode::Char('g'));
        assert_eq!(state.browser_selection, 0);

        state.handle_key(KeyCode::Esc);
        assert!(state.should_quit);

        let mut ctrl_c_state = super::tests::state();
        ctrl_c_state.handle_key_event(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(ctrl_c_state.should_quit);
    }

    #[test]
    fn execute_key_opens_progress_popup_before_generation() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "dumper_tui_progress_{}_{}",
            std::process::id(),
            nonce
        ));
        let mut state = TuiState::new(
            eager_fixture(),
            SelectionManifest::default(),
            directory.join("manifest.toml"),
            directory.join("offsets.rs"),
        );

        state.handle_key(KeyCode::Char('X'));

        let screen = rendered(&mut state);
        assert!(screen.contains("Save and generate"));
        assert!(screen.contains("Saving manifest"));
        assert!(screen.contains("0%"));
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn vim_horizontal_motion_pans_only_the_focused_pane() {
        let mut state = state();
        select(&mut state, "Location");
        state
            .add_selected_with_alias(
                "THIS_IS_A_VERY_LONG_SELECTED_OFFSET_ALIAS_FOR_HORIZONTAL_SCROLLING".into(),
            )
            .unwrap();
        state.active_pane = Pane::Saved;
        let before = rendered(&mut state);
        assert!(before.contains("THIS_IS_A_VERY_LONG_SELECTED_OFFSET_ALIAS"));

        state.handle_key(KeyCode::Char('l'));

        let after = rendered(&mut state);
        assert_ne!(after, before);
        assert_eq!(state.saved_horizontal_scroll, 4);
        assert_eq!(state.browser_horizontal_scroll, 0);
        assert_eq!(state.details_horizontal_scroll, 0);

        state.handle_key(KeyCode::Char('h'));
        assert_eq!(state.saved_horizontal_scroll, 0);

        state.active_pane = Pane::Details;
        let details_before = rendered(&mut state);
        state.handle_key(KeyCode::Right);
        let details_after = rendered(&mut state);
        assert_ne!(details_after, details_before);
        assert_eq!(state.details_horizontal_scroll, 4);
        assert_eq!(state.saved_horizontal_scroll, 0);
    }

    #[test]
    fn automatic_discoveries_are_visible_but_not_editable_selections() {
        let mut state = state();
        Arc::make_mut(&mut state.index).runtime_discoveries[0].outcome =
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
            eager_fixture(),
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

        state.handle_key(KeyCode::Char('X'));
        drive_save_progress(&mut state);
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
        assert!(rendered(&mut state).contains("TslGame stays detached; captured evidence only"));
        drive_save_progress(&mut state);
        assert!(manifest_path.exists());
        let persisted = crate::offset_generator::load_manifest(&manifest_path).unwrap();
        assert_eq!(persisted.layout, state.manifest.layout);
        state.handle_key(KeyCode::Char('X'));
        let generating = rendered(&mut state);
        assert!(generating.contains("Save and generate"));
        assert!(generating.contains("TslGame stays detached; captured evidence only"));
        assert!(state.advance_save_progress());
        let generating_artifacts = rendered(&mut state);
        assert!(generating_artifacts.contains("Generating artifacts"));
        assert!(generating_artifacts.contains("50%"));
        assert!(state.advance_save_progress());
        let complete = rendered(&mut state);
        assert!(complete.contains("Complete"));
        assert!(complete.contains("100%"));
        assert!(state.advance_save_progress());
        assert!(state.save_progress.is_none());

        let generated = std::fs::read_to_string(&output_path).unwrap();
        assert!(
            generated.contains("pub const ACTOR_LOCATION: PropertyOffset = PropertyOffset(0x20);")
        );
        assert!(
            generated.contains("pub const ACTOR_OWNER: PropertyOffset = PropertyOffset(0x30);")
        );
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
        state.handle_key(KeyCode::Char('X'));
        drive_save_progress(&mut state);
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
    fn runtime_execute_progress_finishes_with_save_and_publish() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "dumper_runtime_tui_progress_{}_{}",
            std::process::id(),
            nonce
        ));
        let mut state = TuiState::new_for_runtime_selection(
            fixture(),
            SelectionManifest::default(),
            directory.join("manifest.toml"),
        );

        let header = rendered(&mut state);
        assert!(header.contains("TslGame: DETACHED · availability: not probed"));
        assert!(header.contains("Recapture: R"));

        state.handle_key(KeyCode::Char('X'));
        let publishing = rendered(&mut state);
        assert!(publishing.contains("Save and publish"));
        assert!(publishing.contains("TslGame stays detached; captured evidence only"));
        drive_save_progress(&mut state);

        assert!(state.should_quit);
        assert!(matches!(
            state.exit_action,
            Some(RuntimeSelectionAction::SaveAndPublish(_))
        ));
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn runtime_lowercase_save_stays_detached_and_stops_without_publication() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "dumper_runtime_tui_save_{}_{}",
            std::process::id(),
            nonce
        ));
        let mut state = TuiState::new_for_runtime_selection(
            fixture(),
            SelectionManifest::default(),
            directory.join("manifest.toml"),
        );

        state.handle_key(KeyCode::Char('s'));
        let saving = rendered(&mut state);
        assert!(saving.contains("Save"));
        assert!(saving.contains("TslGame stays detached; captured evidence only"));
        drive_save_progress(&mut state);

        assert!(state.should_quit);
        assert!(matches!(
            state.exit_action,
            Some(RuntimeSelectionAction::SaveOnly(_))
        ));
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn runtime_recapture_saves_then_returns_an_explicit_action() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "dumper_runtime_tui_recapture_{}_{}",
            std::process::id(),
            nonce
        ));
        let manifest_path = directory.join("manifest.toml");
        let mut state = TuiState::new_for_runtime_selection(
            fixture(),
            SelectionManifest::default(),
            manifest_path.clone(),
        );

        state.handle_key(KeyCode::Char('R'));
        let requested = rendered(&mut state);
        assert!(requested.contains("Save and recapture"));
        assert!(requested.contains("TUI closes before locating and attaching to TslGame"));
        drive_save_progress(&mut state);

        assert!(manifest_path.is_file());
        assert!(state.should_quit);
        assert_eq!(state.exit_action, Some(RuntimeSelectionAction::Recapture));
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn detached_offset_generator_explains_that_recapture_is_unavailable() {
        let mut state = state();
        let header = rendered(&mut state);
        assert!(header.contains("TslGame: DETACHED · availability: not probed"));
        assert!(header.contains("Recapture: unavailable"));

        state.handle_key(KeyCode::Char('R'));

        let notice = rendered(&mut state);
        assert!(notice.contains("Recapture unavailable"));
        assert!(notice.contains("dumper run --semantic-discovery"));
        assert!(!state.should_quit);
    }

    #[test]
    fn sdk_browser_is_a_collapsible_package_aggregate_property_tree() {
        let mut state = state();
        assert!(state.browser_rows.iter().all(|row| row.depth == 0));
        state.browser_selection = state
            .browser_rows
            .iter()
            .position(|row| matches!(&row.node, BrowserNode::PackagePath { label, .. } if label == "Engine"))
            .unwrap();
        state.navigate_selected().unwrap();
        state.browser_selection = state
            .browser_rows
            .iter()
            .position(|row| {
                row.depth == 1
                    && matches!(&row.node, BrowserNode::PackagePath { label, .. } if label == "Script")
            })
            .unwrap();
        state.navigate_selected().unwrap();
        state.browser_selection = state
            .browser_rows
            .iter()
            .position(|row| {
                row.depth == 2
                    && matches!(&row.node, BrowserNode::Package(name) if name == "Engine")
            })
            .unwrap();
        state.navigate_selected().unwrap();
        assert!(state.browser_rows.iter().any(|row| {
            row.depth == 3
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
            row.depth == 5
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
        let index = Arc::make_mut(&mut state.index);
        let actor_aggregate = &mut index.packages.get_mut("Engine").unwrap().classes[0];
        actor_aggregate.super_cpp_name = Some("ABaseActor".into());
        actor_aggregate.functions.push(function.clone());
        index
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
        index.packages.insert(
            "First".into(),
            SdkPackage {
                classes: vec![class("First", "Duplicate", "UDuplicate", vec![])],
                ..SdkPackage::default()
            },
        );
        index.packages.insert(
            "Second".into(),
            SdkPackage {
                classes: vec![class("Second", "Duplicate", "UDuplicate", vec![])],
                ..SdkPackage::default()
            },
        );
        index.populate_test_declaration_relationships();
        index.replace_relationships(
            &SdkDeclarationIdentity::Aggregate(actor.clone()),
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Extends,
                SdkDeclarationIdentity::Aggregate(actor.clone()),
                SdkDeclarationIdentity::Aggregate(base.clone()),
            )],
        );
        index.replace_relationships(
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
        index.replace_relationships(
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
        index.verify().unwrap();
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
                BrowserNode::SearchResult {
                    target: BrowserIdentity::Aggregate(identity),
                    ..
                } if *identity == actor
            )
        }));
        state.browser_selection = state
            .browser_rows
            .iter()
            .position(|row| {
                matches!(
                    &row.node,
                    BrowserNode::SearchResult {
                        target: BrowserIdentity::Aggregate(identity),
                        ..
                    } if *identity == actor
                )
            })
            .unwrap();
        state.handle_key(KeyCode::Enter);
        assert!(state.browser_rows.iter().any(|row| {
            matches!(
                &row.node,
                BrowserNode::Relationship(relationship)
                    if relationship.outcome.resolved_target()
                        == Some(&SdkDeclarationIdentity::Aggregate(first.clone()))
            )
        }));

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
            state.selected_browser_tree_row().map(|row| &row.node),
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
        Arc::make_mut(&mut state.index).replace_relationships(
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

        Arc::make_mut(&mut state.index).replace_relationships(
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

        Arc::make_mut(&mut state.index).replace_relationships(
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
    fn layout_only_decoder_row_opens_the_rename_editor() {
        let mut state = state();
        focus_layout_row(&mut state, |row| {
            matches!(
                row,
                LayoutRow::Item { name, .. }
                    if name == crate::selected_layout::DECRYPT_NAME_INDEX
            )
        });

        state.handle_key(KeyCode::Char('e'));

        assert!(matches!(state.input_mode, InputMode::Alias(_)));
    }

    #[test]
    fn layout_rows_show_and_edit_fn_and_const_publication_settings() {
        let mut state = state();
        focus_layout_row(&mut state, |row| {
            matches!(
                row,
                LayoutRow::Item { name, .. }
                    if name == crate::selected_layout::DECRYPT_NAME_INDEX
            )
        });
        state.handle_key(KeyCode::Char('e'));
        assert!(matches!(
            &state.input_mode,
            InputMode::Alias(AliasEditorState {
                action: AliasAction::RenameOutput(item),
                ..
            }) if item == crate::selected_layout::DECRYPT_NAME_INDEX
        ));
        state.input_mode = InputMode::Normal;
        state
            .rename_output(
                crate::selected_layout::DECRYPT_NAME_INDEX,
                "DecodeNameIndex".into(),
            )
            .unwrap();
        let decoder_screen = rendered(&mut state);
        assert!(decoder_screen.contains("DecryptNameIndex -> DecodeNameIndex | [x] fn"));
        assert!(!decoder_screen.contains("function/recipe"));

        select(&mut state, "Location");
        state
            .add_selected_with_alias("ACTOR_LOCATION".into())
            .unwrap();
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "ACTOR_LOCATION"),
        );
        state.handle_key(KeyCode::Char('x'));

        assert!(!state.manifest.layout.is_enabled("ACTOR_LOCATION"));
        let screen = rendered(&mut state);
        assert!(screen.contains("ACTOR_LOCATION | [ ] const"));
        assert!(!screen.contains("function/recipe"));
    }

    #[test]
    fn required_layout_rows_cannot_be_disabled() {
        let mut state = state();
        focus_layout_row(&mut state, |row| {
            matches!(
                row,
                LayoutRow::Item { name, .. }
                    if name == crate::selected_layout::DECRYPT_NAME_INDEX
            )
        });

        let before = rendered(&mut state);
        assert!(before.contains("DecryptNameIndex | [x] fn | locked"));

        state.handle_key(KeyCode::Char('x'));

        assert!(
            state
                .manifest
                .layout
                .is_enabled(crate::selected_layout::DECRYPT_NAME_INDEX)
        );
        assert!(state.message.contains("required publication item"));

        let after = rendered(&mut state);
        assert!(
            after.contains("x unavailable: DecryptNameIndex is a required publication item"),
            "{after}"
        );
    }

    #[test]
    fn layout_groups_support_assignment_sorting_and_independent_viewports() {
        let mut state = state();
        state.saved_view = SavedView::Layout;
        state.saved_selection = 0;
        state.toggle_selected_layout_group();
        state.layout_sort = LayoutSort::Name;
        state.apply_layout_sort().unwrap();
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == crate::selected_layout::DECODER_GROUP)
                .unwrap()
                .items
                .len(),
            2
        );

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
        state.browser.select_rank(state.browser_selection);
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

    fn drive_save_progress(state: &mut TuiState) {
        for _ in 0..4 {
            if state.save_progress.is_none() {
                return;
            }
            assert!(state.advance_save_progress());
        }
        assert!(
            state.save_progress.is_none(),
            "save progress did not finish"
        );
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
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "World")
                .unwrap()
                .items,
            ["A", "C", "B"]
        );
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
        assert_eq!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .find(|group| group.name == "World")
                .unwrap()
                .items,
            ["B", "A", "C"]
        );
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
            ["Core", "Name Decoders", "Actor", "World", "Unassigned"]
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
