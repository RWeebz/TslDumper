use crate::canonical_names::CanonicalDisplayProjection;
#[cfg(test)]
use crate::canonical_names::CanonicalIdentity;
use crate::offset_generator::{
    ReflectionSelection, ReflectionSelector, SelectionManifest, SelectionResolution,
    classify_manifest, save_manifest, suggested_alias, validate_alias, validate_manifest,
};
use crate::runtime_catalog_refresh::{
    RuntimeCatalogRefresh, RuntimeCatalogRefreshMessage, RuntimeCatalogRefreshOutcome,
    RuntimeCatalogRefreshRun, RuntimeRefreshCapability, RuntimeRefreshEvent, RuntimeRefreshItem,
    RuntimeRefreshStatus, RuntimeRefreshTerminal,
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
use ratatui::layout::{Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Borders, Clear, Gauge, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Wrap,
};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Stdout;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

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
enum CatalogSortField {
    LayoutOrder,
    EmittedName,
    CatalogIdentity,
    EmissionState,
    Kind,
    Value,
    Issue,
    OffsetSource,
}

impl CatalogSortField {
    const ALL: [Self; 8] = [
        Self::LayoutOrder,
        Self::EmittedName,
        Self::CatalogIdentity,
        Self::EmissionState,
        Self::Kind,
        Self::Value,
        Self::Issue,
        Self::OffsetSource,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::LayoutOrder => "Layout order",
            Self::EmittedName => "Emitted name",
            Self::CatalogIdentity => "Catalog identity",
            Self::EmissionState => "Emission state",
            Self::Kind => "Kind",
            Self::Value => "Value",
            Self::Issue => "Issue/status",
            Self::OffsetSource => "Offset Source",
        }
    }

    fn direction_labels(self) -> [&'static str; 2] {
        match self {
            Self::LayoutOrder => ["Forward", "Reverse"],
            Self::EmittedName | Self::CatalogIdentity => ["A-to-Z", "Z-to-A"],
            Self::EmissionState => ["Enabled-first", "Disabled-first"],
            Self::Kind => ["const-first", "fn-first"],
            Self::Value => ["Low-to-High", "High-to-Low"],
            Self::Issue => ["Healthy-to-Severe", "Severe-to-Healthy"],
            Self::OffsetSource => ["source A-to-Z", "source Z-to-A"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CatalogSortDirection {
    Primary,
    Secondary,
}

impl CatalogSortDirection {
    fn index(self) -> usize {
        match self {
            Self::Primary => 0,
            Self::Secondary => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CatalogSortScope {
    CurrentGroup(String),
    AllGroups,
}

impl CatalogSortScope {
    fn label(&self) -> String {
        match self {
            Self::CurrentGroup(group) => format!("Current group [{group}]"),
            Self::AllGroups => "All groups".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CatalogSortPreview {
    field: CatalogSortField,
    direction: CatalogSortDirection,
    scope: CatalogSortScope,
}

impl CatalogSortPreview {
    fn label(&self) -> String {
        format!(
            "{} · {} · {}",
            self.field.label(),
            self.field.direction_labels()[self.direction.index()],
            self.scope.label()
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CatalogSortPopupState {
    field_index: usize,
    direction: CatalogSortDirection,
    all_groups: bool,
    current_group: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CatalogSortConfirmation {
    preview: CatalogSortPreview,
    affected_groups: usize,
    affected_rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CatalogFilterEditorState {
    buffer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CatalogFilterRestore {
    selection: Option<LayoutSelectionAnchor>,
    top: usize,
    collapsed_groups: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum LayoutIssue {
    Normal,
    Unsupported,
    Missing,
    Ambiguous,
    Invalid,
}

impl LayoutIssue {
    fn badge(self) -> &'static str {
        match self {
            Self::Normal => "",
            Self::Unsupported => "UNSUP",
            Self::Missing => "MISS",
            Self::Ambiguous => "AMB",
            Self::Invalid => "INVALID",
        }
    }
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
    total_steps: usize,
}

impl SaveProgress {
    fn stage(self) -> &'static str {
        match (self.action, self.completed_steps) {
            (_, completed) if completed == self.total_steps => "Complete",
            (_, 0) => "Saving manifest",
            (SaveAction::Generate | SaveAction::Publish, 1) => "Generating artifacts",
            _ => "Finalizing",
        }
    }

    fn ratio(self) -> f64 {
        self.completed_steps as f64 / self.total_steps as f64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AliasAction {
    Add(Vec<SdkSelector>),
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
    CatalogFilter(CatalogFilterEditorState),
    CatalogSort(CatalogSortPopupState),
    ConfirmCatalogSort(CatalogSortConfirmation),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuntimeRefreshModalPhase {
    Progress,
    Summary,
}

struct RuntimeRefreshModalState {
    refresh_id: crate::sdk_snapshot::RuntimeRefreshId,
    phase: RuntimeRefreshModalPhase,
    latest_sequence: u64,
    events: BTreeMap<RuntimeRefreshItem, RuntimeRefreshEvent>,
    event_order: Vec<RuntimeRefreshItem>,
    selected: usize,
    outcome: Option<RuntimeCatalogRefreshOutcome>,
}

impl RuntimeRefreshModalState {
    fn new(refresh_id: crate::sdk_snapshot::RuntimeRefreshId) -> Self {
        Self {
            refresh_id,
            phase: RuntimeRefreshModalPhase::Progress,
            latest_sequence: 0,
            events: BTreeMap::new(),
            event_order: Vec::new(),
            selected: 0,
            outcome: None,
        }
    }

    fn accept_event(&mut self, event: RuntimeRefreshEvent) -> bool {
        if event.refresh_id != self.refresh_id || event.sequence <= self.latest_sequence {
            return false;
        }
        self.latest_sequence = event.sequence;
        if !self.events.contains_key(&event.item) {
            self.event_order.push(event.item);
        }
        self.events.insert(event.item, event);
        true
    }

    fn selected_event(&self) -> Option<&RuntimeRefreshEvent> {
        self.event_order
            .get(self.selected)
            .and_then(|item| self.events.get(item))
    }

    fn move_selection(&mut self, delta: isize) {
        if self.event_order.is_empty() {
            self.selected = 0;
            return;
        }
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.event_order.len() - 1);
    }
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
        visible_items: usize,
        total_items: usize,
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
    saved_index: Arc<SdkSnapshot>,
    presentation: Arc<CanonicalDisplayProjection>,
    browser: SdkDeclarationBrowser,
    capabilities: SdkCapabilities,
    pub manifest: SelectionManifest,
    saved_manifest: SelectionManifest,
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
    catalog_filter: String,
    catalog_filter_restore: Option<CatalogFilterRestore>,
    catalog_sort_preview: Option<CatalogSortPreview>,
    zoomed_pane: Option<Pane>,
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
    sdk_index_path: Option<PathBuf>,
    runtime_refresh_capability: Option<RuntimeRefreshCapability>,
    runtime_refresh_run: Option<RuntimeCatalogRefreshRun>,
    runtime_refresh_modal: Option<RuntimeRefreshModalState>,
    runtime_candidate_unsaved: bool,
    runtime_debug_candidates: Vec<crate::sdk_snapshot::DiscoveryDebugCandidate>,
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
        let saved_index = index.clone();
        let presentation = Arc::new(presentation);
        let mut browser = SdkDeclarationBrowser::new(index.clone(), presentation.clone());
        browser.set_kind_scope(kind_scope);
        let mut state = Self {
            index,
            saved_index,
            presentation,
            browser,
            capabilities,
            saved_manifest: manifest.clone(),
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
            catalog_filter: String::new(),
            catalog_filter_restore: None,
            catalog_sort_preview: None,
            zoomed_pane: None,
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
            sdk_index_path: None,
            runtime_refresh_capability: None,
            runtime_refresh_run: None,
            runtime_refresh_modal: None,
            runtime_candidate_unsaved: false,
            runtime_debug_candidates: Vec::new(),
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

    pub fn new_for_runtime_selection_with_refresh(
        index: SdkSnapshot,
        manifest: SelectionManifest,
        manifest_path: PathBuf,
        sdk_index_path: PathBuf,
        output_path: PathBuf,
        capability: RuntimeRefreshCapability,
    ) -> Self {
        let mut state = Self::new(index, manifest, manifest_path, output_path);
        state.runtime_selection_mode = true;
        state.sdk_index_path = Some(sdk_index_path);
        state.runtime_refresh_capability = Some(capability);
        state.message =
            "SDK baseline loaded and detached; Attach & Refresh All is available with A".into();
        state
    }

    fn begin_runtime_catalog_refresh(&mut self) {
        let Some(capability) = self.runtime_refresh_capability.clone() else {
            self.show_notice(
                "Attach & Refresh All unavailable",
                "This detached Offset Generator has no private current-session runtime-refresh capability. Run a complete semantic SDK capture to create one.",
            );
            return;
        };
        if self.runtime_refresh_run.is_some() {
            self.message = "a Runtime Catalog Refresh is already active".into();
            return;
        }
        if self.runtime_candidate_unsaved {
            self.show_notice(
                "Save or discard refreshed evidence",
                "The current refreshed catalog is unsaved. Press s to save it or D to discard it before starting another complete refresh.",
            );
            return;
        }
        match RuntimeCatalogRefresh::start((*self.index).clone(), capability) {
            Ok(run) => {
                let refresh_id = run.refresh_id().clone();
                self.runtime_refresh_modal =
                    Some(RuntimeRefreshModalState::new(refresh_id.clone()));
                self.runtime_refresh_run = Some(run);
                self.quit_confirmation = false;
                self.message = format!(
                    "Attach & Refresh All started as {}; catalog editing is locked until detachment",
                    refresh_id.as_str()
                );
            }
            Err(error) => {
                self.show_notice(
                    "Runtime refresh unavailable",
                    format!(
                        "{error:#}\n\nRun a complete SDK recapture if the captured process or handoff is stale."
                    ),
                );
            }
        }
    }

    fn poll_runtime_catalog_refresh(&mut self) -> bool {
        let mut messages = Vec::new();
        if let Some(run) = &self.runtime_refresh_run {
            loop {
                match run.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        if !messages.iter().any(|message| {
                            matches!(message, RuntimeCatalogRefreshMessage::Finished(_))
                        }) {
                            self.message =
                                "Runtime Catalog Refresh worker disconnected unexpectedly".into();
                        }
                        break;
                    }
                }
            }
        }
        if messages.is_empty() {
            return false;
        }

        let mut finished = false;
        for message in messages {
            match message {
                RuntimeCatalogRefreshMessage::Event(event) => {
                    if let Some(modal) = &mut self.runtime_refresh_modal
                        && !modal.accept_event(*event)
                    {
                        self.message =
                            "ignored a stale or non-monotonic runtime refresh event".into();
                    }
                }
                RuntimeCatalogRefreshMessage::Finished(outcome) => {
                    let active_id = self
                        .runtime_refresh_modal
                        .as_ref()
                        .map(|modal| modal.refresh_id.clone());
                    if active_id.as_ref() != Some(&outcome.refresh_id) {
                        self.message =
                            "ignored a terminal outcome from a superseded runtime refresh".into();
                        continue;
                    }
                    match &outcome.terminal {
                        RuntimeRefreshTerminal::Completed {
                            candidate,
                            debug_candidates,
                        } if outcome.detached => {
                            self.runtime_debug_candidates = debug_candidates.clone();
                            self.replace_runtime_index(candidate.as_ref().clone());
                            self.runtime_candidate_unsaved = true;
                            self.message = format!(
                                "runtime refresh {} completed detached; the coherent candidate is unsaved",
                                outcome.refresh_id.as_str()
                            );
                        }
                        RuntimeRefreshTerminal::Completed { .. } => {
                            self.message =
                                "runtime refresh completion was rejected because detachment was not confirmed"
                                    .into();
                        }
                        RuntimeRefreshTerminal::Cancelled { diagnostic } => {
                            self.message = format!(
                                "runtime refresh cancelled; prior accepted catalog preserved: {diagnostic}"
                            );
                        }
                        RuntimeRefreshTerminal::Failed {
                            diagnostic,
                            recapture_required,
                        } => {
                            if *recapture_required {
                                self.runtime_refresh_capability = None;
                            }
                            self.message = if *recapture_required {
                                format!(
                                    "runtime refresh failed; complete SDK recapture required: {diagnostic}"
                                )
                            } else {
                                format!(
                                    "runtime refresh failed; prior accepted catalog preserved: {diagnostic}"
                                )
                            };
                        }
                    }
                    if let Some(modal) = &mut self.runtime_refresh_modal {
                        modal.phase = RuntimeRefreshModalPhase::Summary;
                        modal.outcome = Some(outcome);
                    }
                    finished = true;
                }
            }
        }
        if finished {
            self.runtime_refresh_run = None;
        }
        true
    }

    fn handle_runtime_refresh_modal_key(&mut self, code: KeyCode) -> bool {
        let Some(modal) = &mut self.runtime_refresh_modal else {
            return false;
        };
        match modal.phase {
            RuntimeRefreshModalPhase::Progress => {
                if code == KeyCode::Esc
                    && let Some(run) = &self.runtime_refresh_run
                {
                    run.request_cancellation();
                    self.message =
                        "cancellation requested; waiting for a safe checkpoint and detachment"
                            .into();
                }
            }
            RuntimeRefreshModalPhase::Summary => match code {
                KeyCode::Up | KeyCode::Char('k') => modal.move_selection(-1),
                KeyCode::Down | KeyCode::Char('j') => modal.move_selection(1),
                KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q') => {
                    self.runtime_refresh_modal = None;
                    self.message = if self.runtime_candidate_unsaved {
                        "refreshed candidate loaded and unsaved; s saves, X publishes, D discards"
                            .into()
                    } else {
                        "runtime refresh summary closed; prior accepted catalog remains current"
                            .into()
                    };
                }
                _ => {}
            },
        }
        true
    }

    fn replace_runtime_index(&mut self, snapshot: SdkSnapshot) {
        self.index = Arc::new(snapshot);
        self.capabilities = self.index.capabilities();
        self.presentation = Arc::new(CanonicalDisplayProjection::raw());
        self.browser = SdkDeclarationBrowser::new(self.index.clone(), self.presentation.clone());
        self.traversal = SdkTraversalSession::default();
        self.refresh_resolutions();
        self.rebuild_browser();
    }

    fn discard_runtime_candidate(&mut self) {
        if self.runtime_refresh_run.is_some() {
            self.message =
                "cannot discard while attached; cancel and wait for confirmed detachment".into();
            return;
        }
        if !self.runtime_candidate_unsaved {
            self.message = "there is no unsaved refreshed candidate to discard".into();
            return;
        }
        self.manifest = self.saved_manifest.clone();
        self.replace_runtime_index((*self.saved_index).clone());
        self.runtime_candidate_unsaved = false;
        self.runtime_debug_candidates.clear();
        self.dirty = false;
        self.message =
            "discarded the refreshed candidate and restored the last saved catalog and layout"
                .into();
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
            bool_mask: None,
            selector: ReflectionSelector::ExactPath { path },
        });
        candidate.reconcile_layout()?;
        candidate.layout.assign_to_group(&alias, destination)?;

        self.manifest = candidate;
        self.collapsed_layout_groups.remove(destination);
        self.saved_view = SavedView::Layout;
        self.catalog_sort_preview = None;
        self.layout_selection = Some(LayoutSelectionAnchor::Item(alias));
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    #[cfg(test)]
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
        let old_mask = format!("{old}_MASK");
        if self.manifest.reflection[index].bool_mask.as_deref() == Some(old_mask.as_str()) {
            self.manifest.reflection[index].bool_mask = Some(format!("{alias}_MASK"));
        }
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
            self.restore_layout_selection();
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

    fn event_poll_timeout(&self, now: Instant) -> Option<Duration> {
        let search = self.search_debounce_remaining(now);
        if self.runtime_refresh_run.is_some() {
            Some(
                search
                    .unwrap_or(Duration::from_millis(50))
                    .min(Duration::from_millis(50)),
            )
        } else {
            search
        }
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
            total_steps: if matches!(action, SaveAction::Generate)
                || (action == SaveAction::Publish && self.sdk_index_path.is_some())
            {
                2
            } else {
                1
            },
        });
    }

    fn advance_save_progress(&mut self) -> bool {
        let Some(progress) = self.save_progress else {
            return false;
        };
        if progress.completed_steps == progress.total_steps {
            self.save_progress = None;
            let result = self.complete_save_action(progress.action);
            self.report(result);
            return true;
        }

        let result = match progress.completed_steps {
            0 => self.persist_current_review(),
            1 if matches!(progress.action, SaveAction::Generate | SaveAction::Publish) => {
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

    fn persist_current_review(&mut self) -> anyhow::Result<()> {
        if let Some(index_path) = &self.sdk_index_path
            && self.index.runtime_refresh_id.is_some()
        {
            crate::offset_generator::save_runtime_review_pair(
                index_path,
                &self.index,
                &self.manifest_path,
                &self.manifest,
            )?;
            self.saved_index = self.index.clone();
            self.saved_manifest = self.manifest.clone();
            self.runtime_candidate_unsaved = false;
            self.runtime_debug_candidates.clear();
        } else {
            save_manifest(&self.manifest_path, &self.manifest)?;
            self.saved_manifest = self.manifest.clone();
        }
        Ok(())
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
                if self.sdk_index_path.is_some() {
                    self.exit_action = None;
                    self.should_quit = false;
                    self.message = format!(
                        "saved enriched SDK index and manifest; {} remains available",
                        "Attach & Refresh All"
                    );
                } else {
                    self.exit_action = Some(RuntimeSelectionAction::SaveOnly(request));
                    self.should_quit = true;
                }
            }
            SaveAction::Publish => {
                let request = self.manifest.runtime_request()?;
                self.dirty = false;
                if self.sdk_index_path.is_some() {
                    self.exit_action = None;
                    self.should_quit = false;
                    self.refresh_resolutions();
                    self.message = format!(
                        "saved the accepted refresh epoch and transactionally published {}",
                        self.output_path.display()
                    );
                } else {
                    self.exit_action = Some(RuntimeSelectionAction::SaveAndPublish(request));
                    self.should_quit = true;
                }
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
        let filter = self.catalog_filter.trim().to_lowercase();
        for (group_index, group) in self.manifest.layout.groups.iter().enumerate() {
            let group_matches = !filter.is_empty() && group.name.to_lowercase().contains(&filter);
            let mut items = group
                .items
                .iter()
                .enumerate()
                .filter(|(_, name)| {
                    filter.is_empty()
                        || group_matches
                        || name.to_lowercase().contains(&filter)
                        || self
                            .manifest
                            .layout
                            .output_name(name)
                            .to_lowercase()
                            .contains(&filter)
                })
                .map(|(item_index, name)| (item_index, name.clone()))
                .collect::<Vec<_>>();
            if !filter.is_empty() && !group_matches && items.is_empty() {
                continue;
            }
            rows.push(LayoutRow::Group {
                group_index,
                name: group.name.clone(),
                visible_items: items.len(),
                total_items: group.items.len(),
            });
            if filter.is_empty() && self.collapsed_layout_groups.contains(&group.name) {
                continue;
            }
            if let Some(preview) = &self.catalog_sort_preview
                && match &preview.scope {
                    CatalogSortScope::CurrentGroup(name) => name == &group.name,
                    CatalogSortScope::AllGroups => true,
                }
            {
                self.sort_layout_items(&mut items, preview);
            }
            rows.extend(items.into_iter().map(|(item_index, name)| LayoutRow::Item {
                group_index,
                item_index,
                name,
            }));
        }
        rows
    }

    fn sort_layout_items(&self, items: &mut [(usize, String)], preview: &CatalogSortPreview) {
        if preview.field == CatalogSortField::LayoutOrder {
            if preview.direction == CatalogSortDirection::Secondary {
                items.reverse();
            }
            return;
        }
        items.sort_by(|left, right| {
            self.compare_layout_items(&left.1, &right.1, preview.field, preview.direction)
        });
    }

    fn compare_layout_items(
        &self,
        left: &str,
        right: &str,
        field: CatalogSortField,
        direction: CatalogSortDirection,
    ) -> Ordering {
        let comparison = match field {
            CatalogSortField::LayoutOrder => Ordering::Equal,
            CatalogSortField::EmittedName => natural_case_insensitive_cmp(
                self.manifest.layout.output_name(left),
                self.manifest.layout.output_name(right),
            )
            .then_with(|| natural_case_insensitive_cmp(left, right)),
            CatalogSortField::CatalogIdentity => natural_case_insensitive_cmp(left, right),
            CatalogSortField::EmissionState => {
                let left = !self.manifest.layout.is_enabled(left);
                let right = !self.manifest.layout.is_enabled(right);
                left.cmp(&right)
            }
            CatalogSortField::Kind => {
                let rank = |name: &str| {
                    usize::from(
                        SelectedOffsetLayout::output_kind(name)
                            == crate::selected_layout::SelectedOutputKind::Function,
                    )
                };
                rank(left).cmp(&rank(right))
            }
            CatalogSortField::Value => {
                return compare_optional_last(
                    self.layout_item_value(left),
                    self.layout_item_value(right),
                    direction == CatalogSortDirection::Secondary,
                );
            }
            CatalogSortField::Issue => self
                .layout_item_issue(left)
                .cmp(&self.layout_item_issue(right)),
            CatalogSortField::OffsetSource => {
                let left = self.layout_item_source_sort_key(left);
                let right = self.layout_item_source_sort_key(right);
                natural_case_insensitive_cmp(&left.0, &right.0)
                    .then_with(|| natural_case_insensitive_cmp(&left.1, &right.1))
            }
        };
        if direction == CatalogSortDirection::Secondary {
            comparison.reverse()
        } else {
            comparison
        }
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
            self.layout_selection = rows.get(self.saved_selection).map(LayoutRow::anchor);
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
                ReflectionSelector::TArrayMember { path, member } => format!(
                    "{} + deterministic TArray::{member:?}: {}",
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

    fn layout_item_source_sort_key(&self, name: &str) -> (String, String) {
        let family = if matches!(name, "DecryptNameIndex" | "DecryptNameNumber") {
            "Bootstrap semantic discovery"
        } else if self
            .manifest
            .reflection
            .iter()
            .any(|entry| entry.name == name)
        {
            if self
                .index
                .authority_model
                .reviewed_build_binding()
                .is_some()
            {
                "Reviewed build-pinned SDK authority"
            } else {
                "GObjects reflection"
            }
        } else if name.ends_with("_RECIPE") || matches!(name, "ACTOR_CONTAINER" | "ACTORS_ARRAY") {
            "Runtime semantic discovery"
        } else {
            "GObjects reflection"
        };
        (family.into(), self.layout_item_source(name))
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

    fn layout_item_issue(&self, name: &str) -> LayoutIssue {
        match self.layout_item_status(name).to_ascii_lowercase().as_str() {
            "unsupported" => LayoutIssue::Unsupported,
            "missing" => LayoutIssue::Missing,
            "ambiguous" => LayoutIssue::Ambiguous,
            "invalid" => LayoutIssue::Invalid,
            _ => LayoutIssue::Normal,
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
        if (self.dirty || self.runtime_candidate_unsaved) && !self.quit_confirmation {
            self.quit_confirmation = true;
            self.message =
                "unsaved layout or refreshed evidence: press q again to quit without saving".into();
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
        if self.catalog_filter_active() {
            self.message = "clear the Catalog filter before changing Layout Group folds".into();
            return;
        }
        if !self.collapsed_layout_groups.remove(&name) {
            self.collapsed_layout_groups.insert(name);
        }
        self.saved_selection = self
            .saved_selection
            .min(self.saved_item_count().saturating_sub(1));
        self.remember_visible_layout_selection();
    }

    fn collapse_all_layout_groups(&mut self) {
        if self.catalog_filter_active() {
            self.message = "clear the Catalog filter before collapsing Layout Groups".into();
            return;
        }
        let selected_parent = match self.selected_layout_row() {
            Some(LayoutRow::Item { group_index, .. }) => self
                .manifest
                .layout
                .groups
                .get(group_index)
                .map(|group| group.name.clone()),
            Some(LayoutRow::Group { name, .. }) => Some(name),
            None => None,
        };
        self.collapsed_layout_groups = self
            .manifest
            .layout
            .groups
            .iter()
            .map(|group| group.name.clone())
            .collect();
        if let Some(group) = selected_parent {
            self.layout_selection = Some(LayoutSelectionAnchor::Group(group));
        }
        self.restore_layout_selection();
        self.message = "collapsed all Layout Groups; presentation only".into();
    }

    fn expand_all_layout_groups(&mut self) {
        if self.catalog_filter_active() {
            self.message = "clear the Catalog filter before expanding Layout Groups".into();
            return;
        }
        if let Some(LayoutRow::Item { group_index, .. }) = self.selected_layout_row()
            && let Some(group) = self.manifest.layout.groups.get(group_index)
        {
            self.layout_selection = Some(LayoutSelectionAnchor::Group(group.name.clone()));
        }
        self.collapsed_layout_groups.clear();
        self.restore_layout_selection();
        self.message = "expanded all Layout Groups; presentation only".into();
    }

    fn catalog_filter_active(&self) -> bool {
        !self.catalog_filter.is_empty()
    }

    fn begin_catalog_filter(&mut self) {
        self.input_mode = InputMode::CatalogFilter(CatalogFilterEditorState {
            buffer: self.catalog_filter.clone(),
        });
        self.message.clear();
    }

    fn apply_catalog_filter(&mut self, query: String) {
        let query = query.trim().to_owned();
        if query.is_empty() {
            self.clear_catalog_filter();
            return;
        }
        if !self.catalog_filter_active() {
            self.remember_visible_layout_selection();
            self.catalog_filter_restore = Some(CatalogFilterRestore {
                selection: self.layout_selection.clone(),
                top: self.saved_top,
                collapsed_groups: self.collapsed_layout_groups.clone(),
            });
        }
        self.catalog_filter = query;
        let rows = self.layout_rows();
        if let Some(index) = self
            .layout_selection
            .as_ref()
            .and_then(|anchor| rows.iter().position(|row| row.anchor() == *anchor))
        {
            self.saved_selection = index;
        } else {
            self.saved_selection = 0;
            self.saved_top = 0;
            self.layout_selection = rows.first().map(LayoutRow::anchor);
        }
        self.restore_layout_selection();
        self.message = if rows.is_empty() {
            format!(
                "no Offset Catalog rows match '{}'; press / to edit or Esc to clear",
                self.catalog_filter
            )
        } else {
            format!(
                "Catalog filter '{}' shows {} of {} items",
                self.catalog_filter,
                self.filtered_layout_item_count(),
                self.total_layout_item_count()
            )
        };
    }

    fn clear_catalog_filter(&mut self) {
        if !self.catalog_filter_active() {
            self.message = "Catalog filter is already clear".into();
            return;
        }
        self.catalog_filter.clear();
        if let Some(restore) = self.catalog_filter_restore.take() {
            self.collapsed_layout_groups = restore.collapsed_groups;
            self.layout_selection = restore.selection;
            self.saved_top = restore.top;
        }
        self.restore_layout_selection();
        self.message = "Catalog filter cleared; selection, viewport, and folds restored".into();
    }

    fn handle_catalog_filter_key(&mut self, code: KeyCode) {
        let InputMode::CatalogFilter(mut editor) = self.input_mode.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.message = "Catalog filter edit cancelled".into();
            }
            KeyCode::Backspace => {
                editor.buffer.pop();
                self.input_mode = InputMode::CatalogFilter(editor);
            }
            KeyCode::Enter => {
                self.input_mode = InputMode::Normal;
                self.apply_catalog_filter(editor.buffer);
            }
            KeyCode::Char(character) => {
                editor.buffer.push(character);
                self.input_mode = InputMode::CatalogFilter(editor);
            }
            _ => self.input_mode = InputMode::CatalogFilter(editor),
        }
    }

    fn total_layout_item_count(&self) -> usize {
        self.manifest
            .layout
            .groups
            .iter()
            .map(|group| group.items.len())
            .sum()
    }

    fn filtered_layout_item_count(&self) -> usize {
        self.layout_rows()
            .iter()
            .filter(|row| matches!(row, LayoutRow::Item { .. }))
            .count()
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
                                if !self.catalog_filter_active() {
                                    self.catalog_sort_preview = None;
                                }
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
        if self.catalog_filter_active() {
            anyhow::bail!("clear the Catalog filter before grabbing a Layout Group or item");
        }
        if self.catalog_sort_preview.is_some() {
            anyhow::bail!("discard or apply the Catalog sort preview before grabbing a Layout row");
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
        let Some(LayoutRow::Group {
            group_index, name, ..
        }) = self.selected_layout_row()
        else {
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

    fn begin_catalog_sort(&mut self) -> anyhow::Result<()> {
        if self.catalog_filter_active() {
            anyhow::bail!("clear the Catalog filter before previewing a sort");
        }
        let group_index = match self.selected_layout_row() {
            Some(LayoutRow::Group { group_index, .. })
            | Some(LayoutRow::Item { group_index, .. }) => group_index,
            None => anyhow::bail!("select a Layout Group or item before sorting the Catalog"),
        };
        let current_group = self.manifest.layout.groups[group_index].name.clone();
        self.input_mode = InputMode::CatalogSort(CatalogSortPopupState {
            field_index: 0,
            direction: CatalogSortDirection::Primary,
            all_groups: false,
            current_group,
        });
        self.message.clear();
        Ok(())
    }

    fn handle_catalog_sort_key(&mut self, code: KeyCode) {
        let InputMode::CatalogSort(mut popup) = self.input_mode.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.message = "Catalog sort popup cancelled; preview unchanged".into();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                popup.field_index = popup.field_index.saturating_sub(1);
                self.input_mode = InputMode::CatalogSort(popup);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                popup.field_index = popup
                    .field_index
                    .saturating_add(1)
                    .min(CatalogSortField::ALL.len().saturating_sub(1));
                self.input_mode = InputMode::CatalogSort(popup);
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h') | KeyCode::Char('l') => {
                popup.direction = match popup.direction {
                    CatalogSortDirection::Primary => CatalogSortDirection::Secondary,
                    CatalogSortDirection::Secondary => CatalogSortDirection::Primary,
                };
                self.input_mode = InputMode::CatalogSort(popup);
            }
            KeyCode::Tab => {
                popup.all_groups = !popup.all_groups;
                self.input_mode = InputMode::CatalogSort(popup);
            }
            KeyCode::Enter => {
                let field = CatalogSortField::ALL[popup.field_index];
                let scope = if popup.all_groups {
                    CatalogSortScope::AllGroups
                } else {
                    CatalogSortScope::CurrentGroup(popup.current_group)
                };
                let preview = CatalogSortPreview {
                    field,
                    direction: popup.direction,
                    scope,
                };
                self.remember_visible_layout_selection();
                self.catalog_sort_preview = Some(preview.clone());
                self.input_mode = InputMode::Normal;
                self.restore_layout_selection();
                self.message = format!(
                    "Catalog sort preview active: {}; press O to apply or Esc to discard",
                    preview.label()
                );
            }
            _ => self.input_mode = InputMode::CatalogSort(popup),
        }
    }

    fn preview_group_order(&self, group_index: usize, preview: &CatalogSortPreview) -> Vec<String> {
        let mut items = self.manifest.layout.groups[group_index]
            .items
            .iter()
            .enumerate()
            .map(|(index, name)| (index, name.clone()))
            .collect::<Vec<_>>();
        self.sort_layout_items(&mut items, preview);
        items.into_iter().map(|(_, name)| name).collect()
    }

    fn candidate_manifest_for_catalog_sort(
        &self,
        preview: &CatalogSortPreview,
    ) -> anyhow::Result<(SelectionManifest, usize, usize)> {
        let mut candidate = self.manifest.clone();
        let mut affected_groups = 0;
        let mut affected_rows = 0;
        for group_index in 0..candidate.layout.groups.len() {
            let applies = match &preview.scope {
                CatalogSortScope::CurrentGroup(name) => {
                    candidate.layout.groups[group_index].name == *name
                }
                CatalogSortScope::AllGroups => true,
            };
            if !applies {
                continue;
            }
            let ordered = self.preview_group_order(group_index, preview);
            if candidate.layout.groups[group_index].items != ordered {
                affected_groups += 1;
                affected_rows += ordered.len();
                let group_name = candidate.layout.groups[group_index].name.clone();
                candidate
                    .layout
                    .apply_group_item_order(&group_name, ordered)?;
            }
        }
        validate_manifest(&candidate)
            .context("validate complete sorted Offset Manifest candidate")?;
        Ok((candidate, affected_groups, affected_rows))
    }

    fn begin_apply_catalog_sort(&mut self) -> anyhow::Result<()> {
        if self.catalog_filter_active() {
            anyhow::bail!("clear the Catalog filter before applying a sort preview");
        }
        let preview = self
            .catalog_sort_preview
            .clone()
            .context("there is no Catalog sort preview to apply; press o to create one")?;
        if preview.scope == CatalogSortScope::AllGroups {
            let (_, affected_groups, affected_rows) =
                self.candidate_manifest_for_catalog_sort(&preview)?;
            self.input_mode = InputMode::ConfirmCatalogSort(CatalogSortConfirmation {
                preview,
                affected_groups,
                affected_rows,
            });
            return Ok(());
        }
        self.apply_catalog_sort_preview(&preview)
    }

    fn apply_catalog_sort_preview(&mut self, preview: &CatalogSortPreview) -> anyhow::Result<()> {
        let selected = self.layout_selection.clone();
        let top = self.saved_top;
        let (candidate, affected_groups, affected_rows) =
            self.candidate_manifest_for_catalog_sort(preview)?;
        if affected_groups == 0 {
            self.catalog_sort_preview = None;
            self.message =
                "Catalog sort application was a no-op; preview cleared and manifest unchanged"
                    .into();
            return Ok(());
        }
        self.manifest = candidate;
        self.catalog_sort_preview = None;
        self.dirty = true;
        self.layout_selection = selected;
        self.saved_top = top;
        self.restore_layout_selection();
        self.message = format!(
            "applied Catalog sort transactionally to {affected_groups} group(s), {affected_rows} row(s)"
        );
        Ok(())
    }

    fn handle_catalog_sort_confirmation_key(&mut self, code: KeyCode) {
        let InputMode::ConfirmCatalogSort(confirmation) = self.input_mode.clone() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.message =
                    "all-groups Catalog sort cancelled; preview and manifest unchanged".into();
            }
            KeyCode::Enter => {
                self.input_mode = InputMode::Normal;
                let result = self.apply_catalog_sort_preview(&confirmation.preview);
                self.report(result);
            }
            _ => self.input_mode = InputMode::ConfirmCatalogSort(confirmation),
        }
    }

    fn discard_catalog_sort_preview(&mut self) {
        if self.catalog_sort_preview.take().is_some() {
            self.restore_layout_selection();
            self.message = "Catalog sort preview discarded; persisted Layout order restored".into();
        }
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
            if let Some(LayoutRow::Group {
                group_index, name, ..
            }) = self.selected_layout_row()
            {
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
                let content_y = area.y.saturating_add(
                    if pane == Pane::Saved && self.saved_view == SavedView::Layout {
                        2
                    } else {
                        1
                    },
                );
                if mouse.row < content_y {
                    return;
                }
                let row = mouse.row.saturating_sub(content_y) as usize;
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
                Some(LayoutRow::Group {
                    group_index, name, ..
                }) => vec![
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
                    format!("Stable catalog identity: {name}"),
                    format!(
                        "Emitted output name: {}",
                        self.manifest.layout.output_name(&name)
                    ),
                    format!(
                        "Output-name mapping: {name} -> {}{}",
                        self.manifest.layout.output_name(&name),
                        if self.manifest.layout.output_name(&name) == name {
                            " (canonical)"
                        } else {
                            " (override)"
                        }
                    ),
                    format!(
                        "Generated form: {}",
                        SelectedOffsetLayout::output_kind(&name).label()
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
                    AliasAction::RenameOutput(_) => "rename cancelled; layout unchanged".into(),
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
        if self.handle_runtime_refresh_modal_key(code) {
            return;
        }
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
        if matches!(self.input_mode, InputMode::CatalogFilter(_)) {
            self.handle_catalog_filter_key(code);
            return;
        }
        if matches!(self.input_mode, InputMode::CatalogSort(_)) {
            self.handle_catalog_sort_key(code);
            return;
        }
        if matches!(self.input_mode, InputMode::ConfirmCatalogSort(_)) {
            self.handle_catalog_sort_confirmation_key(code);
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
            | InputMode::CatalogFilter(_)
            | InputMode::CatalogSort(_)
            | InputMode::ConfirmCatalogSort(_)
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
                };
                if self.zoomed_pane.is_some() {
                    self.zoomed_pane = Some(self.active_pane);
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
            KeyCode::Char('/') => match (self.active_pane, self.saved_view) {
                (Pane::Browser, _) => {
                    self.search_pending_since = None;
                    self.input_mode = InputMode::Search(self.search.clone());
                }
                (Pane::Saved, SavedView::Layout) => self.begin_catalog_filter(),
                (Pane::Saved, SavedView::Targets | SavedView::Evidence) | (Pane::Details, _) => {
                    self.message =
                            "Catalog filtering is available only from the focused Offset Catalog Layout view"
                                .into();
                }
            },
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
            KeyCode::Char('a') => {
                if self.catalog_filter_active() {
                    self.message =
                        "clear the Catalog filter before adding a selected offset".into();
                } else {
                    self.begin_add_alias();
                }
            }
            KeyCode::Char('e') => match self.selected_layout_row() {
                Some(LayoutRow::Group { .. }) if self.catalog_filter_active() => {
                    self.message = "clear the Catalog filter before renaming a Layout Group".into();
                }
                Some(LayoutRow::Group { .. }) => self.begin_group_name_input(true),
                Some(LayoutRow::Item { name, .. })
                    if !crate::selected_layout::is_locked_item(&name) =>
                {
                    self.begin_alias_editor(
                        self.manifest.layout.output_name(&name).to_owned(),
                        AliasAction::RenameOutput(name),
                    );
                }
                Some(LayoutRow::Item { name, .. }) => {
                    self.message =
                        format!("{name} is a canonical locked identity and cannot be renamed");
                }
                None => {}
            },
            KeyCode::Char('x')
                if self.active_pane == Pane::Saved && self.saved_view == SavedView::Layout =>
            {
                let result = self.toggle_selected_output();
                self.report(result);
            }
            KeyCode::Char('r') => {
                if self.catalog_filter_active() {
                    self.message =
                        "clear the Catalog filter before retargeting a catalog selection".into();
                } else if let Some(index) = self.selected_saved_index() {
                    let result = self.retarget_saved_to_selected(index);
                    self.report(result);
                }
            }
            KeyCode::Char('d') => {
                if self.catalog_filter_active() {
                    self.message =
                        "clear the Catalog filter before deleting items or Layout Groups".into();
                } else if let Some(index) = self.selected_saved_index() {
                    let result = self.remove_saved(index);
                    self.report(result);
                } else if matches!(self.selected_layout_row(), Some(LayoutRow::Group { .. })) {
                    let result = self.delete_selected_group();
                    self.report(result);
                }
            }
            KeyCode::Char('n') if self.active_pane == Pane::Saved => {
                if self.catalog_filter_active() {
                    self.message = "clear the Catalog filter before creating a Layout Group".into();
                } else {
                    self.begin_group_name_input(false);
                }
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
                Pane::Saved if self.saved_view == SavedView::Layout => {
                    let result = self.begin_catalog_sort();
                    self.report(result);
                }
                Pane::Saved | Pane::Details => {
                    self.message =
                        "Sort Catalog is available only from the focused Offset Catalog Layout view"
                            .into();
                }
            },
            KeyCode::Char('O')
                if self.active_pane == Pane::Saved && self.saved_view == SavedView::Layout =>
            {
                let result = self.begin_apply_catalog_sort();
                self.report(result);
            }
            KeyCode::Char('O') => {
                self.message =
                    "Catalog sort application is available only from the focused Offset Catalog Layout view"
                        .into();
            }
            KeyCode::Char('-') if self.active_pane == Pane::Saved => {
                if self.saved_view == SavedView::Layout {
                    self.collapse_all_layout_groups();
                } else {
                    self.message =
                        "bulk Layout Group folding is available only in Layout view".into();
                }
            }
            KeyCode::Char('+') if self.active_pane == Pane::Saved => {
                if self.saved_view == SavedView::Layout {
                    self.expand_all_layout_groups();
                } else {
                    self.message =
                        "bulk Layout Group folding is available only in Layout view".into();
                }
            }
            KeyCode::Char('-') | KeyCode::Char('+') => {
                self.message =
                    "bulk Layout Group folding is available only in the focused Offset Catalog Layout view"
                        .into();
            }
            KeyCode::Char('z') => {
                if self.zoomed_pane == Some(self.active_pane) {
                    self.zoomed_pane = None;
                    self.message = "returned to split panes".into();
                } else {
                    self.zoomed_pane = Some(self.active_pane);
                    self.message = format!(
                        "{:?} pane zoomed; Tab cycles full-width panes",
                        self.active_pane
                    );
                }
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
            KeyCode::Char('A') => self.begin_runtime_catalog_refresh(),
            KeyCode::Char('D') => self.discard_runtime_candidate(),
            KeyCode::Char('t') => {
                if let Some(target) = self.selected_target() {
                    let result = self.toggle_runtime_target(target);
                    self.report(result);
                } else if self.selected_compatibility() {
                    self.toggle_local_player_compatibility();
                }
            }
            KeyCode::Char('q') => self.request_quit(),
            KeyCode::Esc => {
                if self.catalog_filter_active() {
                    self.clear_catalog_filter();
                } else if self.catalog_sort_preview.is_some() {
                    self.discard_catalog_sort_preview();
                } else if self.zoomed_pane.take().is_some() {
                    self.message = "returned to split panes".into();
                } else {
                    self.request_quit();
                }
            }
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
) -> anyhow::Result<()> {
    run_with_presentation(
        index,
        CanonicalDisplayProjection::raw(),
        manifest,
        manifest_path,
        output_path,
    )
}

pub fn run_with_presentation(
    index: SdkSnapshot,
    presentation: CanonicalDisplayProjection,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    output_path: PathBuf,
) -> anyhow::Result<()> {
    run_with_presentation_and_scope(
        index,
        presentation,
        KindScope::all(),
        manifest,
        manifest_path,
        output_path,
    )
}

pub fn run_with_presentation_and_scope(
    index: SdkSnapshot,
    presentation: CanonicalDisplayProjection,
    kind_scope: KindScope,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    output_path: PathBuf,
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
    while !state.should_quit {
        state.poll_runtime_catalog_refresh();
        terminal.terminal.draw(|frame| draw(frame, &mut state))?;
        if state.advance_save_progress() {
            continue;
        }
        let timeout = state.event_poll_timeout(Instant::now());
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
) -> anyhow::Result<RuntimeSelectionAction> {
    let mut terminal = TerminalSession::enter()?;
    let mut state = TuiState::new_for_runtime_selection(index, manifest, manifest_path);
    while !state.should_quit {
        state.poll_runtime_catalog_refresh();
        terminal.terminal.draw(|frame| draw(frame, &mut state))?;
        if state.advance_save_progress() {
            continue;
        }
        let timeout = state.event_poll_timeout(Instant::now());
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

pub fn run_runtime_selection_with_refresh(
    index: SdkSnapshot,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    sdk_index_path: PathBuf,
    output_path: PathBuf,
    capability: RuntimeRefreshCapability,
) -> anyhow::Result<RuntimeSelectionAction> {
    let mut terminal = TerminalSession::enter()?;
    let mut state = TuiState::new_for_runtime_selection_with_refresh(
        index,
        manifest,
        manifest_path,
        sdk_index_path,
        output_path,
        capability,
    );
    while !state.should_quit {
        state.poll_runtime_catalog_refresh();
        terminal.terminal.draw(|frame| draw(frame, &mut state))?;
        if state.advance_save_progress() {
            continue;
        }
        let timeout = state.event_poll_timeout(Instant::now());
        match read_tui_event(timeout, "read SDK-first Runtime Catalog Refresh input")? {
            Some(Event::Key(key)) if key.kind == KeyEventKind::Press => state.handle_key_event(key),
            Some(Event::Mouse(mouse)) => state.handle_mouse(mouse),
            Some(_) => {}
            None => {
                state.apply_pending_search(Instant::now());
                state.poll_runtime_catalog_refresh();
            }
        }
    }
    Ok(state.exit_action.unwrap_or_else(|| {
        RuntimeSelectionAction::SaveOnly(
            state
                .manifest
                .runtime_request()
                .unwrap_or_else(|_| RuntimeDiscoveryRequest::empty()),
        )
    }))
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
            "TslGame: {} · Recapture: {} · Runtime refresh: {}\nCapture: {} · Refresh: {} · Build: {} · Authority: {}\nSearch: {}  Path: {}  accumulated: 0x{:X}  selected path total: {selected_total}  SDK sort: {:?}",
            if state.runtime_refresh_run.is_some() {
                "ATTACHED (bounded refresh)"
            } else {
                "DETACHED · availability: not probed"
            },
            if state.runtime_selection_mode { "R" } else { "unavailable" },
            state.runtime_refresh_capability.as_ref().map_or("unavailable", |capability| {
                if capability.debug_discovery_enabled() {
                    "A (debug diagnostics enabled)"
                } else {
                    "A"
                }
            }),
            state.index.provenance.capture_id.as_str(),
            state.index.runtime_refresh_id.as_ref().map_or("-", |id| id.as_str()),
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
    state.browser_area = Rect::default();
    state.saved_area = Rect::default();
    state.details_area = Rect::default();
    match state.zoomed_pane {
        Some(Pane::Browser) => {
            state.browser_area = areas[1];
            state.browser_capacity = areas[1].height.saturating_sub(2).max(1) as usize;
        }
        Some(Pane::Saved) => {
            state.saved_area = areas[1];
            state.saved_capacity = areas[1]
                .height
                .saturating_sub(if state.saved_view == SavedView::Layout {
                    3
                } else {
                    2
                })
                .max(1) as usize;
        }
        Some(Pane::Details) => {
            state.details_area = areas[1];
            state.details_capacity = areas[1].height.saturating_sub(2).max(1) as usize;
        }
        None => {
            state.browser_area = panes[0];
            state.saved_area = right[0];
            state.details_area = right[1];
            state.browser_capacity = panes[0].height.saturating_sub(2).max(1) as usize;
            state.saved_capacity = right[0]
                .height
                .saturating_sub(if state.saved_view == SavedView::Layout {
                    3
                } else {
                    2
                })
                .max(1) as usize;
            state.details_capacity = right[1].height.saturating_sub(2).max(1) as usize;
        }
    }
    state.ensure_visible();
    state.refresh_browser_projection();
    if state.browser_area.width > 0 {
        draw_browser(frame, state.browser_area, state);
    }
    if state.saved_area.width > 0 {
        draw_saved(frame, state.saved_area, state);
    }
    if state.details_area.width > 0 {
        draw_details(frame, state.details_area, state);
    }
    let input = match &state.input_mode {
        InputMode::Normal => String::new(),
        InputMode::Search(value) => format!("search> {value}"),
        InputMode::CatalogFilter(editor) => format!("Catalog filter> {}", editor.buffer),
        InputMode::CatalogSort(popup) => format!(
            "Sort Catalog> {} · {} · {}",
            CatalogSortField::ALL[popup.field_index].label(),
            CatalogSortField::ALL[popup.field_index].direction_labels()[popup.direction.index()],
            if popup.all_groups {
                "All groups"
            } else {
                "Current group"
            }
        ),
        InputMode::ConfirmCatalogSort(confirmation) => format!(
            "Confirm sort> {} group(s), {} row(s)",
            confirmation.affected_groups, confirmation.affected_rows
        ),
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
    let actions = context_actions(state);
    frame.render_widget(
        Paragraph::new(format!("{actions}\n{}\n{}", input, state.message))
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::ALL).title("Actions")),
        areas[2],
    );
    if state.runtime_refresh_modal.is_some() {
        draw_runtime_refresh_modal(frame, state);
    } else if let Some(progress) = state.save_progress {
        draw_save_progress(frame, progress);
    } else if state.quit_confirmation {
        draw_quit_confirmation(frame);
    } else {
        match &state.input_mode {
            InputMode::Search(buffer) => {
                draw_search_dialog(frame, buffer, state.search_pending_since.is_some());
            }
            InputMode::CatalogFilter(editor) => draw_catalog_filter(frame, editor),
            InputMode::CatalogSort(popup) => draw_catalog_sort(frame, popup),
            InputMode::ConfirmCatalogSort(confirmation) => {
                draw_catalog_sort_confirmation(frame, confirmation)
            }
            InputMode::Alias(editor) => draw_alias_dialog(frame, editor),
            InputMode::GroupPicker(picker) => draw_group_picker(frame, picker, state),
            InputMode::KindFilter(picker) => draw_kind_filter(frame, picker),
            InputMode::Notice(notice) => draw_notice(frame, notice),
            InputMode::Normal | InputMode::GroupName { .. } | InputMode::LayoutGrab(_) => {}
        }
    }
}

fn context_actions(state: &TuiState) -> String {
    if let Some(modal) = &state.runtime_refresh_modal {
        return match modal.phase {
            RuntimeRefreshModalPhase::Progress => {
                "Runtime refresh: checklist updates live · Esc request cooperative cancellation · catalog edits locked"
                    .into()
            }
            RuntimeRefreshModalPhase::Summary => {
                "Detached refresh summary: j/k inspect evidence · Enter/Esc close · s save · X publish · D discard"
                    .into()
            }
        };
    }
    match &state.input_mode {
        InputMode::CatalogFilter(_) => {
            "Catalog filter: type literal text · Backspace edit · Enter apply/clear · Esc cancel edit"
                .into()
        }
        InputMode::CatalogSort(_) => {
            "Sort Catalog: j/k field · h/l direction · Tab scope · Enter preview · Esc cancel"
                .into()
        }
        InputMode::ConfirmCatalogSort(_) => {
            "Apply all-groups Catalog sort: Enter confirm transaction · Esc cancel".into()
        }
        InputMode::Alias(_) | InputMode::GroupName { .. } | InputMode::GroupPicker(_) => {
            "Editor: Enter accept · Esc cancel · Backspace edit".into()
        }
        InputMode::KindFilter(_) => {
            "Declaration kinds: j/k choose · Space toggle · Enter apply · Esc cancel".into()
        }
        InputMode::LayoutGrab(_) => {
            "Layout grab: j/k or arrows move · Home/End boundary · Enter/Space commit · Esc restore"
                .into()
        }
        InputMode::Search(_) => {
            "SDK search: type query · Backspace edit · Enter apply now · Esc close".into()
        }
        InputMode::Notice(_) => "Notice: Enter/Esc close".into(),
        InputMode::Normal => {
            let zoom = if state.zoomed_pane.is_some() {
                "z split · Tab cycle zoom · Esc unwind"
            } else {
                "z zoom · Tab panes"
            };
            match (state.active_pane, state.saved_view) {
                (Pane::Browser, _) => format!(
                    "Browser: j/k move · h/l pan · / search · f kinds · o sort · Enter open · {zoom}\nGlobal: s save · X execute · R recapture · q quit"
                ),
                (Pane::Saved, SavedView::Layout) => format!(
                    "Layout: j/k move · h/l Name pan · / filter · Enter fold · -/+ all · o preview · O apply · e name · x emit · m group · Space grab · {zoom}\nGlobal: v view · s save · X execute · q quit"
                ),
                (Pane::Saved, SavedView::Targets) => format!(
                    "Targets: j/k move · t toggle · v view · {zoom}\nGlobal: s save · X execute · R recapture · q quit"
                ),
                (Pane::Saved, SavedView::Evidence) => format!(
                    "Evidence: j/k move · h/l pan · v view · {zoom}\nGlobal: s save · X execute · q quit"
                ),
                (Pane::Details, _) => format!(
                    "Details: j/k scroll · h/l pan · {zoom}\nGlobal: s save · X execute · q quit"
                ),
            }
        }
    }
}

fn draw_runtime_refresh_modal(frame: &mut ratatui::Frame<'_>, state: &TuiState) {
    let Some(modal) = &state.runtime_refresh_modal else {
        return;
    };
    let area = centered_rect(88, 82, frame.area());
    let detached = modal
        .outcome
        .as_ref()
        .is_some_and(|outcome| outcome.detached);
    let title = match modal.phase {
        RuntimeRefreshModalPhase::Progress => "Attach & Refresh All — live provisional catalog",
        RuntimeRefreshModalPhase::Summary => "Runtime Catalog Refresh — detached evidence summary",
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if detached {
            Color::Green
        } else {
            Color::Yellow
        }))
        .title(title);
    let inner = block.inner(area);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Percentage(54),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(inner);
    let accepted = modal
        .events
        .values()
        .filter(|event| {
            matches!(event.item, RuntimeRefreshItem::Target(_))
                && event.status == RuntimeRefreshStatus::Unique
        })
        .count();
    let omitted = modal
        .events
        .values()
        .filter(|event| {
            matches!(event.item, RuntimeRefreshItem::Target(_))
                && matches!(
                    event.status,
                    RuntimeRefreshStatus::Missing
                        | RuntimeRefreshStatus::Ambiguous
                        | RuntimeRefreshStatus::Unsupported
                        | RuntimeRefreshStatus::ReadFailed
                        | RuntimeRefreshStatus::Blocked
                )
        })
        .count();
    let elapsed = modal
        .outcome
        .as_ref()
        .map(|outcome| outcome.elapsed)
        .or_else(|| {
            modal
                .event_order
                .last()
                .and_then(|item| modal.events.get(item))
                .map(|event| event.elapsed)
        })
        .unwrap_or_default();
    let state_line = match &modal.outcome {
        None => "ATTACHED / refresh active".to_owned(),
        Some(outcome) if outcome.detached => "DETACHED / live memory access ended".to_owned(),
        Some(_) => "DETACHMENT NOT CONFIRMED".to_owned(),
    };
    let registry_prerequisites = state
        .index
        .registry_walks
        .iter()
        .map(|walk| {
            format!(
                "{:?} complete {}/{} (accepted {})",
                walk.role,
                walk.accounting.accounted,
                walk.accounting.reported,
                walk.accounting.accepted
            )
        })
        .collect::<Vec<_>>()
        .join(" · ");
    let summary = format!(
        "{}\nRefresh: {} · targets accepted: {} · targets omitted/blocked: {} · elapsed: {:.2?}\nSDK prerequisites: {}",
        state_line,
        modal.refresh_id.as_str(),
        accepted,
        omitted,
        elapsed,
        if registry_prerequisites.is_empty() {
            "verified in the durable SDK Baseline".into()
        } else {
            registry_prerequisites
        }
    );
    let checklist = modal
        .event_order
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let event = modal.events.get(item)?;
            let progress = event
                .progress
                .map(|progress| format!(" {}/{}", progress.completed, progress.total))
                .unwrap_or_default();
            Some(format!(
                "{} {:<29} {:<11}{}",
                if index == modal.selected { ">" } else { " " },
                runtime_refresh_item_label(*item),
                runtime_refresh_status_label(event.status),
                progress
            ))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let details = modal.selected_event().map_or_else(
        || "Waiting for the first semantic progress event.".to_owned(),
        |event| {
            let mut lines = vec![
                format!(
                    "{} · {} · sequence {} · elapsed {:.2?}",
                    runtime_refresh_item_label(event.item),
                    runtime_refresh_status_label(event.status),
                    event.sequence,
                    event.elapsed
                ),
                event.diagnostic.clone(),
            ];
            if modal.phase == RuntimeRefreshModalPhase::Summary {
                lines.push(format!(
                    "Comparison: {}",
                    runtime_refresh_comparison(&state.saved_index, &state.index, event.item)
                ));
            } else {
                lines.push(
                    "Provisional only — accepted SDK and catalog remain unchanged while attached."
                        .into(),
                );
            }
            match &event.provisional_outcome {
                Some(crate::runtime_catalog_refresh::ProvisionalRuntimeOutcome::Discovery(
                    record,
                )) => {
                    lines.push(format!(
                        "Candidates: examined {} · viable {} · accepted {} · anchors {} · validations {} · dependencies {}",
                        record.accounting.examined,
                        record.accounting.viable,
                        record.accounting.accepted,
                        record.anchors.len(),
                        record.validations.len(),
                        record.dependencies.len()
                    ));
                    if let Some(value) = record.outcome.value() {
                        lines.push(format!("Typed projection: {value:?}"));
                    }
                    if !record.dependencies.is_empty() {
                        lines.push(format!("Dependencies: {:?}", record.dependencies));
                    }
                    if !record.anchors.is_empty() {
                        lines.push(format!("Semantic anchors: {:?}", record.anchors));
                    }
                    if !record.validations.is_empty() {
                        lines.push(format!("Validation samples: {:?}", record.validations));
                    }
                }
                Some(crate::runtime_catalog_refresh::ProvisionalRuntimeOutcome::Target(
                    record,
                )) => {
                    lines.push(format!(
                        "Candidates: examined {} · viable {} · accepted {} · dependencies {} · blockers {}",
                        record.accounting.examined,
                        record.accounting.viable,
                        record.accounting.accepted,
                        record.dependencies.len(),
                        record.blocked_by.len()
                    ));
                    if let Some(recipe) = record.outcome.value() {
                        lines.push(format!("Complete typed recipe: {recipe:?}"));
                    }
                    if !record.dependencies.is_empty() {
                        lines.push(format!("Dependencies: {:?}", record.dependencies));
                    }
                    if !record.blocked_by.is_empty() {
                        lines.push(format!("Blocked by: {:?}", record.blocked_by));
                    }
                    if !record.anchors.is_empty() {
                        lines.push(format!("Semantic anchors: {:?}", record.anchors));
                    }
                    if !record.validations.is_empty() {
                        lines.push(format!("Validation samples: {:?}", record.validations));
                    }
                }
                None => {}
            }
            if modal.phase == RuntimeRefreshModalPhase::Summary {
                lines.extend(runtime_debug_candidate_lines(state, event.item));
            }
            lines.join("\n")
        },
    );
    let footer = match modal.phase {
        RuntimeRefreshModalPhase::Progress => {
            "Esc requests cancellation at the next safe operation/bounded-batch checkpoint."
        }
        RuntimeRefreshModalPhase::Summary => {
            "j/k inspect · Enter/Esc close · refreshed evidence remains unsaved until s or X."
        }
    };
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(summary).style(Style::default().fg(Color::Cyan)),
        rows[0],
    );
    frame.render_widget(
        Paragraph::new(checklist)
            .block(Block::default().borders(Borders::TOP).title("Checklist"))
            .wrap(Wrap { trim: false }),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new(details)
            .block(Block::default().borders(Borders::TOP).title("Evidence"))
            .wrap(Wrap { trim: false }),
        rows[2],
    );
    frame.render_widget(
        Paragraph::new(footer).style(Style::default().fg(Color::Yellow)),
        rows[3],
    );
}

fn runtime_debug_candidate_lines(state: &TuiState, item: RuntimeRefreshItem) -> Vec<String> {
    let matches_item = |candidate: &crate::sdk_snapshot::DiscoveryDebugCandidate| {
        let crate::sdk_snapshot::DiscoveryReference::Runtime(discovery) = candidate.discovery
        else {
            return false;
        };
        match item {
            RuntimeRefreshItem::Discovery(id) => discovery == id,
            RuntimeRefreshItem::Target(target) => {
                target.required_discoveries().contains(&discovery)
            }
            RuntimeRefreshItem::Stage(_) => false,
        }
    };
    let candidates = state
        .runtime_debug_candidates
        .iter()
        .filter(|candidate| matches_item(candidate))
        .take(2)
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![
        "DEBUG DIAGNOSTIC ONLY — ephemeral Live Addresses below are never saved or published."
            .into(),
    ];
    for candidate in candidates {
        lines.push(format!(
            "Debug candidate #{} · storage RVA {} · {} · rejection predicates {}",
            candidate.candidate_index,
            candidate
                .storage_rva
                .map(|rva| format!("0x{rva:08X}"))
                .unwrap_or_else(|| "none".into()),
            if candidate.accepted {
                "accepted"
            } else {
                "rejected"
            },
            candidate.rejection_predicates.len()
        ));
        if let Some(step) = candidate.steps.first() {
            let values = step
                .selected_values
                .iter()
                .chain(&step.raw_values)
                .take(4)
                .map(|value| format!("0x{value:016X}"))
                .collect::<Vec<_>>();
            lines.push(format!(
                "{} · ephemeral values: {}",
                step.label,
                if values.is_empty() {
                    "none".into()
                } else {
                    values.join(", ")
                }
            ));
        }
    }
    lines
}

fn runtime_refresh_item_label(item: RuntimeRefreshItem) -> String {
    match item {
        RuntimeRefreshItem::Stage(stage) => format!("{stage:?}"),
        RuntimeRefreshItem::Discovery(id) => format!("{id:?}"),
        RuntimeRefreshItem::Target(target) => target.label().to_owned(),
    }
}

fn runtime_refresh_status_label(status: RuntimeRefreshStatus) -> &'static str {
    match status {
        RuntimeRefreshStatus::Pending => "pending",
        RuntimeRefreshStatus::Running => "running",
        RuntimeRefreshStatus::Unique => "unique",
        RuntimeRefreshStatus::Missing => "missing",
        RuntimeRefreshStatus::Ambiguous => "ambiguous",
        RuntimeRefreshStatus::Unsupported => "unsupported",
        RuntimeRefreshStatus::ReadFailed => "read_failed",
        RuntimeRefreshStatus::Blocked => "blocked",
        RuntimeRefreshStatus::Cancelling => "cancelling",
        RuntimeRefreshStatus::Cancelled => "cancelled",
        RuntimeRefreshStatus::Failed => "failed",
        RuntimeRefreshStatus::Detached => "detached",
    }
}

fn runtime_refresh_comparison(
    previous: &SdkSnapshot,
    current: &SdkSnapshot,
    item: RuntimeRefreshItem,
) -> &'static str {
    match item {
        RuntimeRefreshItem::Stage(_) => "workflow stage",
        RuntimeRefreshItem::Discovery(id) => classify_refresh_outcomes(
            previous
                .runtime_discoveries
                .iter()
                .find(|record| record.id == id)
                .map(|record| (&record.outcome, record.outcome.value().is_some())),
            current
                .runtime_discoveries
                .iter()
                .find(|record| record.id == id)
                .map(|record| (&record.outcome, record.outcome.value().is_some())),
        ),
        RuntimeRefreshItem::Target(target) => classify_refresh_outcomes(
            previous
                .runtime_target_outcomes
                .iter()
                .find(|record| record.target == target)
                .map(|record| (&record.outcome, record.outcome.value().is_some())),
            current
                .runtime_target_outcomes
                .iter()
                .find(|record| record.target == target)
                .map(|record| (&record.outcome, record.outcome.value().is_some())),
        ),
    }
}

fn classify_refresh_outcomes<T: PartialEq>(
    previous: Option<(&T, bool)>,
    current: Option<(&T, bool)>,
) -> &'static str {
    match (previous, current) {
        (None, Some((_, true))) => "added",
        (None, Some((_, false))) => "newly omitted",
        (Some((_, true)), None) => "removed",
        (Some((_, true)), Some((_, false))) => "newly omitted",
        (Some((left, _)), Some((right, _))) if left == right => "unchanged",
        (Some(_), Some(_)) => "changed",
        (Some(_), None) => "removed",
        (None, None) => "unchanged",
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

fn draw_catalog_filter(frame: &mut ratatui::Frame<'_>, editor: &CatalogFilterEditorState) {
    let area = centered_rect(64, 30, frame.area());
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(format!(
            "Case-insensitive literal filter\n{}\n\nMatches stable catalog identity, emitted Name, and Layout Group.\nA matching group reveals all of its items.\n\nEnter apply (empty clears) · Esc cancel · Backspace edit",
            editor.buffer
        ))
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title("Filter Offset Catalog"),
        ),
        area,
    );
}

fn draw_catalog_sort(frame: &mut ratatui::Frame<'_>, popup: &CatalogSortPopupState) {
    let area = centered_rect(70, 64, frame.area());
    let rows = CatalogSortField::ALL
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let direction = field.direction_labels()[popup.direction.index()];
            let cursor = if index == popup.field_index { ">" } else { " " };
            Line::from(Span::styled(
                format!("{cursor} {:<18} {direction}", field.label()),
                if index == popup.field_index {
                    Style::default()
                        .bg(Color::Blue)
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                },
            ))
        })
        .chain([
            Line::from(""),
            Line::from(format!(
                "Scope: {}",
                if popup.all_groups {
                    "All groups"
                } else {
                    "Current group"
                }
            )),
            Line::from(format!("Current group: [{}]", popup.current_group)),
            Line::from(""),
            Line::from("j/k or ↑/↓ field · h/l or ←/→ direction"),
            Line::from("Tab scope · Enter preview only · Esc cancel"),
        ])
        .collect::<Vec<_>>();
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(rows).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title("Sort Catalog"),
        ),
        area,
    );
}

fn draw_catalog_sort_confirmation(
    frame: &mut ratatui::Frame<'_>,
    confirmation: &CatalogSortConfirmation,
) {
    let area = centered_rect(64, 30, frame.area());
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(format!(
            "{}\n\nAffected Layout Groups: {}\nAffected item rows: {}\n\nGroup headers remain fixed. The complete candidate is validated before replacement.\n\nEnter apply transactionally · Esc cancel",
            confirmation.preview.label(),
            confirmation.affected_groups,
            confirmation.affected_rows
        ))
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title("Apply Catalog sort to all groups?"),
        ),
        area,
    );
}

fn draw_alias_dialog(frame: &mut ratatui::Frame<'_>, editor: &AliasEditorState) {
    let area = centered_rect(68, 38, frame.area());
    let title = match &editor.action {
        AliasAction::Add(_) => "Add selected offset alias · Step 1 of 2",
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
                AliasAction::Add(_) => "Ready: alias is valid and unique.",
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
        (AliasAction::RenameOutput(_), true) => "Enter unavailable · Esc cancel · Backspace edit",
        (AliasAction::RenameOutput(_), false) => "Enter accept · Esc cancel · Backspace edit",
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

#[derive(Debug, Clone, Copy)]
struct LayoutTableColumns {
    name_width: usize,
    value_width: usize,
    show_kind: bool,
    show_value: bool,
}

fn layout_table_columns(area: Rect, state: &TuiState) -> Option<LayoutTableColumns> {
    const STATE_WIDTH: usize = 5;
    const KIND_WIDTH: usize = 5;
    const ISSUE_WIDTH: usize = 7;
    const MIN_NAME_WIDTH: usize = 6;
    let width = area.width.saturating_sub(2) as usize;
    let value_width = state
        .manifest
        .layout
        .groups
        .iter()
        .flat_map(|group| &group.items)
        .map(|name| {
            state
                .layout_item_value(name)
                .map_or_else(|| "—".into(), |value| format!("0x{value:X}"))
        })
        .map(|value| UnicodeWidthStr::width(value.as_str()))
        .chain(std::iter::once(UnicodeWidthStr::width("Value")))
        .max()
        .unwrap_or(5)
        .min(18);
    let minimum = STATE_WIDTH + 1 + MIN_NAME_WIDTH + 1 + ISSUE_WIDTH;
    if width < minimum {
        return None;
    }
    let show_value = width >= minimum + 1 + value_width;
    let show_kind = show_value && width >= minimum + 1 + value_width + 1 + KIND_WIDTH;
    let fixed = STATE_WIDTH
        + ISSUE_WIDTH
        + 2
        + usize::from(show_value) * (value_width + 1)
        + usize::from(show_kind) * (KIND_WIDTH + 1);
    Some(LayoutTableColumns {
        name_width: width.saturating_sub(fixed).max(MIN_NAME_WIDTH),
        value_width,
        show_kind,
        show_value,
    })
}

fn layout_header(columns: LayoutTableColumns) -> String {
    let mut line = format!(
        "{} {}",
        pad_display_width("State", 5, false),
        pad_display_width("Name", columns.name_width, false)
    );
    if columns.show_kind {
        line.push(' ');
        line.push_str(&pad_display_width("Kind", 5, false));
    }
    if columns.show_value {
        line.push(' ');
        line.push_str(&pad_display_width("Value", columns.value_width, true));
    }
    line.push(' ');
    line.push_str(&pad_display_width("Issue", 7, false));
    line
}

fn layout_table_row(
    state: &TuiState,
    row: LayoutRow,
    columns: LayoutTableColumns,
) -> (String, Color) {
    let (state_marker, name, kind, value, issue, color) = match row {
        LayoutRow::Group {
            name,
            visible_items,
            total_items,
            ..
        } => {
            let expanded =
                state.catalog_filter_active() || !state.collapsed_layout_groups.contains(&name);
            let count = if state.catalog_filter_active() {
                format!("{visible_items}/{total_items}")
            } else {
                total_items.to_string()
            };
            let blocked = name == UNASSIGNED_GROUP && total_items > 0;
            (
                String::new(),
                format!("{} [{name}] ({count})", if expanded { "▾" } else { "▸" }),
                String::new(),
                String::new(),
                if blocked {
                    "BLOCKED".into()
                } else {
                    String::new()
                },
                if blocked { Color::Red } else { Color::Cyan },
            )
        }
        LayoutRow::Item { name, .. } => {
            let locked = crate::selected_layout::is_locked_item(&name);
            let required = state.layout_item_required(&name);
            let enabled = state.manifest.layout.is_enabled(&name);
            let state_marker = if locked {
                "[L]"
            } else if required {
                "[R]"
            } else if enabled {
                "[x]"
            } else {
                "[ ]"
            };
            let output_name = state.manifest.layout.output_name(&name);
            let display_name = if output_name == name {
                output_name.to_owned()
            } else {
                format!("~{output_name}")
            };
            let issue = state.layout_item_issue(&name);
            (
                state_marker.into(),
                display_name,
                SelectedOffsetLayout::output_kind(&name).label().into(),
                state
                    .layout_item_value(&name)
                    .map_or_else(|| "—".into(), |value| format!("0x{value:X}")),
                issue.badge().into(),
                match issue {
                    LayoutIssue::Invalid | LayoutIssue::Ambiguous | LayoutIssue::Missing => {
                        Color::Red
                    }
                    LayoutIssue::Unsupported => Color::Yellow,
                    LayoutIssue::Normal if !enabled => Color::DarkGray,
                    LayoutIssue::Normal => Color::White,
                },
            )
        }
    };
    let visible_name = name_viewport(
        &name,
        state.saved_horizontal_scroll as usize,
        columns.name_width,
    );
    let mut line = format!(
        "{} {}",
        pad_display_width(&state_marker, 5, false),
        pad_display_width(&visible_name, columns.name_width, false)
    );
    if columns.show_kind {
        line.push(' ');
        line.push_str(&pad_display_width(&kind, 5, false));
    }
    if columns.show_value {
        line.push(' ');
        line.push_str(&pad_display_width(
            value.as_str(),
            columns.value_width,
            true,
        ));
    }
    line.push(' ');
    line.push_str(&pad_display_width(&issue, 7, false));
    (line, color)
}

fn draw_saved(frame: &mut ratatui::Frame<'_>, area: Rect, state: &TuiState) {
    let border = if state.active_pane == Pane::Saved {
        Color::Yellow
    } else {
        Color::DarkGray
    };
    if state.saved_view == SavedView::Layout {
        let rows = state.layout_rows();
        let capacity = area.height.saturating_sub(3).max(1) as usize;
        let start = state.saved_top.min(rows.len().saturating_sub(1));
        let end = start.saturating_add(capacity).min(rows.len());
        let range = if rows.is_empty() {
            "0/0".into()
        } else {
            format!("{}-{}/{}", start + 1, end, rows.len())
        };
        let overflow = format!(
            "{}{}",
            if start > 0 { "↑" } else { "" },
            if end < rows.len() { "↓" } else { "" }
        );
        let projection = state.catalog_sort_preview.as_ref().map_or_else(
            || "persisted Layout order".into(),
            CatalogSortPreview::label,
        );
        let filter = if state.catalog_filter_active() {
            format!(
                " · filter '{}' {}/{}",
                state.catalog_filter,
                state.filtered_layout_item_count(),
                state.total_layout_item_count()
            )
        } else {
            String::new()
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border))
            .title(format!(
                "Offset Catalog · {projection}{filter} · {range}{overflow}"
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let Some(columns) = layout_table_columns(area, state) else {
            let guidance = if state.zoomed_pane == Some(Pane::Saved) {
                "Offset Catalog is too narrow to render safely.\nWiden the terminal."
            } else {
                "Offset Catalog is too narrow to render safely.\nPress z to zoom this pane."
            };
            frame.render_widget(
                Paragraph::new(guidance)
                    .style(Style::default().fg(Color::Yellow))
                    .wrap(Wrap { trim: false }),
                inner,
            );
            return;
        };
        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(1)])
            .split(inner);
        frame.render_widget(
            Paragraph::new(layout_header(columns)).style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            sections[0],
        );
        let row_count = rows.len();
        let items = rows
            .into_iter()
            .enumerate()
            .skip(start)
            .take(capacity)
            .map(|(index, row)| {
                let (line, color) = layout_table_row(state, row, columns);
                let style = if index == state.saved_selection && state.active_pane == Pane::Saved {
                    Style::default()
                        .bg(Color::Blue)
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else if index == state.saved_selection {
                    Style::default()
                        .bg(Color::DarkGray)
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(color)
                };
                ListItem::new(Line::from(Span::styled(line, style)))
            })
            .collect::<Vec<_>>();
        frame.render_widget(List::new(items), sections[1]);
        if row_count > capacity {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("↑"))
                .end_symbol(Some("↓"));
            let mut scrollbar_state = ScrollbarState::new(row_count)
                .position(start)
                .viewport_content_length(capacity);
            frame.render_stateful_widget(
                scrollbar,
                area.inner(Margin {
                    vertical: 1,
                    horizontal: 0,
                }),
                &mut scrollbar_state,
            );
        }
        return;
    }
    let capacity = area.height.saturating_sub(2) as usize;
    let start = state.saved_top;
    let lines: Vec<(String, Color)> = match state.saved_view {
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
        SavedView::Layout => unreachable!("Layout view returned above"),
    };
    let items = lines
        .into_iter()
        .enumerate()
        .map(|(index, (line, color))| {
            let style = if index == state.saved_selection && state.active_pane == Pane::Saved {
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else if index == state.saved_selection {
                Style::default().bg(Color::DarkGray).fg(Color::White)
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
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border))
                .title(format!("Offset catalog · {:?}", state.saved_view)),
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

fn name_viewport(value: &str, offset: usize, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let mut skipped = 0;
    let remaining = value
        .chars()
        .filter(|character| {
            let cells = UnicodeWidthChar::width(*character).unwrap_or(0);
            if skipped < offset {
                skipped = skipped.saturating_add(cells);
                false
            } else {
                true
            }
        })
        .collect::<String>();
    if UnicodeWidthStr::width(remaining.as_str()) <= width {
        return remaining;
    }
    if width == 1 {
        return "…".into();
    }
    let available = width - 1;
    let mut used: usize = 0;
    let mut visible = String::new();
    for character in remaining.chars() {
        let cells = UnicodeWidthChar::width(character).unwrap_or(0);
        if used.saturating_add(cells) > available {
            break;
        }
        visible.push(character);
        used += cells;
    }
    visible.push('…');
    visible
}

fn pad_display_width(value: &str, width: usize, right_aligned: bool) -> String {
    let used = UnicodeWidthStr::width(value).min(width);
    let padding = " ".repeat(width.saturating_sub(used));
    if right_aligned {
        format!("{padding}{value}")
    } else {
        format!("{value}{padding}")
    }
}

fn compare_optional_last(left: Option<u64>, right: Option<u64>, reverse: bool) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) if reverse => right.cmp(&left),
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn natural_case_insensitive_cmp(left: &str, right: &str) -> Ordering {
    let left = left.as_bytes();
    let right = right.as_bytes();
    let (mut left_index, mut right_index) = (0, 0);
    while left_index < left.len() && right_index < right.len() {
        if left[left_index].is_ascii_digit() && right[right_index].is_ascii_digit() {
            let left_end = (left_index..left.len())
                .find(|index| !left[*index].is_ascii_digit())
                .unwrap_or(left.len());
            let right_end = (right_index..right.len())
                .find(|index| !right[*index].is_ascii_digit())
                .unwrap_or(right.len());
            let left_digits = &left[left_index..left_end];
            let right_digits = &right[right_index..right_end];
            let left_significant = left_digits.iter().position(|byte| *byte != b'0').map_or(
                &left_digits[left_digits.len().saturating_sub(1)..],
                |index| &left_digits[index..],
            );
            let right_significant = right_digits.iter().position(|byte| *byte != b'0').map_or(
                &right_digits[right_digits.len().saturating_sub(1)..],
                |index| &right_digits[index..],
            );
            let ordering = left_significant
                .len()
                .cmp(&right_significant.len())
                .then_with(|| left_significant.cmp(right_significant))
                .then_with(|| left_digits.len().cmp(&right_digits.len()));
            if ordering != Ordering::Equal {
                return ordering;
            }
            left_index = left_end;
            right_index = right_end;
            continue;
        }
        let ordering = left[left_index]
            .to_ascii_lowercase()
            .cmp(&right[right_index].to_ascii_lowercase());
        if ordering != Ordering::Equal {
            return ordering;
        }
        left_index += 1;
        right_index += 1;
    }
    left.len().cmp(&right.len())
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
            runtime_refresh_id: Some(
                crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-tui-v1").unwrap(),
            ),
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
        snapshot.bind_runtime_refresh_epoch(
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-tui-v1").unwrap(),
        );
        snapshot.populate_test_declaration_relationships();
        snapshot
    }

    fn state() -> TuiState {
        TuiState::new(
            fixture(),
            SelectionManifest::default(),
            "manifest.yaml".into(),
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
        snapshot.bind_runtime_refresh_epoch(
            snapshot
                .runtime_refresh_id
                .clone()
                .expect("fixture has a refresh identity"),
        );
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
        index.provenance.build.game_version = "build-pinned-6A79AC3D".into();
        index.provenance.build.module.timestamp = binding.module.timestamp;
        index.provenance.build.module.image_size = binding.module.image_size;
        index.bootstrap_discoveries.clear();
        index.runtime_discoveries.clear();
        index.runtime_refresh_id = None;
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
            root.join("manifest.yaml"),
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
            bool_mask: None,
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
        let loaded = crate::offset_generator::load_manifest(&root.join("manifest.yaml")).unwrap();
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
            "manifest.yaml".into(),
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
        assert!(dialog.contains("Rename generated constant"));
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
        assert_eq!(state.manifest.reflection[0].name, "LOCATION");
        assert_eq!(
            state.manifest.layout.output_name("LOCATION"),
            "ACTOR_LOCATION"
        );
        assert!(
            state
                .manifest
                .layout
                .groups
                .iter()
                .any(|group| group.items.iter().any(|item| item == "LOCATION"))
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
            directory.join("manifest.yaml"),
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
        assert!(before.contains("THIS_IS_A"));
        assert!(
            !before.contains("THIS_IS_A_VERY_LONG_SELECTED_OFFSET_ALIAS_FOR_HORIZONTAL_SCROLLING")
        );
        assert!(before.contains("State"));
        assert!(before.contains("Issue"));

        state.handle_key(KeyCode::Char('l'));

        let after = rendered(&mut state);
        assert_ne!(after, before);
        assert!(after.contains("State"));
        assert!(after.contains("Issue"));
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
        let manifest_path = directory.join("offset-selections.yaml");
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
        assert!(rendered(&mut state).contains("BLOCKED"));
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
        assert!(rendered(&mut state).contains("Sort Catalog"));
        state.handle_key(KeyCode::Down);
        state.handle_key(KeyCode::Enter);
        assert!(matches!(
            state.catalog_sort_preview,
            Some(CatalogSortPreview {
                field: CatalogSortField::EmittedName,
                ..
            })
        ));
        assert_eq!(state.manifest.layout, persisted_order);

        state.handle_key(KeyCode::Char('O'));
        assert!(state.catalog_sort_preview.is_none());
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
        let provenance_path = crate::offset_generator::provenance_path_for(&output_path);
        let provenance = crate::selected_publication::load_provenance(&provenance_path).unwrap();
        fn item_name(item: &crate::selected_publication::SelectedCatalogItem) -> &str {
            match item {
                crate::selected_publication::SelectedCatalogItem::Alias { name, .. }
                | crate::selected_publication::SelectedCatalogItem::Recipe { name, .. }
                | crate::selected_publication::SelectedCatalogItem::Projection { name, .. } => {
                    name.as_str()
                }
                crate::selected_publication::SelectedCatalogItem::Decoder { function } => {
                    function.name.as_str()
                }
            }
        }
        let location_index = provenance
            .items
            .iter()
            .position(|item| item_name(item) == "ACTOR_LOCATION")
            .unwrap();
        let owner_index = provenance
            .items
            .iter()
            .position(|item| item_name(item) == "ACTOR_OWNER")
            .unwrap();
        assert!(location_index < owner_index);
        assert!(matches!(
            &provenance.items[location_index],
            crate::selected_publication::SelectedCatalogItem::Alias {
                value: crate::runtime_publication::HexU64(0x20),
                authority:
                    crate::selected_publication::SelectedAliasAuthority::PropertyOffsetAlias { .. },
                ..
            }
        ));
        assert!(matches!(
            &provenance.items[owner_index],
            crate::selected_publication::SelectedCatalogItem::Alias {
                value: crate::runtime_publication::HexU64(0x30),
                authority:
                    crate::selected_publication::SelectedAliasAuthority::PropertyOffsetAlias { .. },
                ..
            }
        ));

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
        assert!(rendered(&mut state).contains("BLOCKED"));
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
            directory.join("manifest.yaml"),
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

    fn refresh_baseline() -> SdkSnapshot {
        let mut baseline = fixture();
        baseline.runtime_refresh_id = None;
        baseline.runtime_discoveries.clear();
        baseline.runtime_request = RuntimeDiscoveryRequest::empty();
        baseline.runtime_target_outcomes.clear();
        baseline.verify().unwrap();
        baseline
    }

    fn refresh_candidate() -> SdkSnapshot {
        let mut candidate = eager_fixture();
        candidate.runtime_refresh_id = None;
        for discovery in &mut candidate.runtime_discoveries {
            discovery.runtime_refresh_id = None;
        }
        for outcome in &mut candidate.runtime_target_outcomes {
            outcome.runtime_refresh_id = None;
        }
        candidate
    }

    fn refresh_attempt(
        candidate: SdkSnapshot,
    ) -> crate::runtime_catalog_refresh::ScriptedRefreshAttempt {
        let gworld = candidate
            .runtime_discoveries
            .iter()
            .find(|record| record.id == crate::sdk_snapshot::RuntimeOffsetId::GWorld)
            .unwrap()
            .clone();
        crate::runtime_catalog_refresh::ScriptedRefreshAttempt {
            steps: vec![crate::runtime_catalog_refresh::ScriptedRefreshStep::Event(
                crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
                    item: RuntimeRefreshItem::Discovery(
                        crate::sdk_snapshot::RuntimeOffsetId::GWorld,
                    ),
                    status: RuntimeRefreshStatus::Unique,
                    progress: Some(
                        crate::runtime_catalog_refresh::RuntimeRefreshProgress::new(1, 1).unwrap(),
                    ),
                    provisional_outcome: Some(
                        crate::runtime_catalog_refresh::ProvisionalRuntimeOutcome::Discovery(
                            gworld,
                        ),
                    ),
                    diagnostic: "GWorld selected one validated candidate".into(),
                },
            )],
            terminal: RuntimeRefreshTerminal::Completed {
                candidate: Box::new(candidate),
                debug_candidates: Vec::new(),
            },
            detached: true,
        }
    }

    fn drain_runtime_refresh(state: &mut TuiState) {
        for _ in 0..100_000 {
            state.poll_runtime_catalog_refresh();
            if state.runtime_refresh_run.is_none() {
                return;
            }
            std::thread::yield_now();
        }
        panic!("scripted Runtime Catalog Refresh did not complete");
    }

    #[test]
    fn runtime_refresh_capability_is_visible_only_in_its_session_and_provisional_events_do_not_mutate_the_baseline()
     {
        let baseline = refresh_baseline();
        let mut detached = TuiState::new_for_runtime_selection(
            baseline.clone(),
            SelectionManifest::default(),
            "manifest.yaml".into(),
        );
        assert!(rendered(&mut detached).contains("Runtime refresh: unavailable"));

        let candidate = refresh_candidate();
        let adapter = crate::runtime_catalog_refresh::ScriptedRuntimeCatalogRefreshAdapter::new([
            refresh_attempt(candidate.clone()),
        ]);
        let capability = RuntimeRefreshCapability::new(&baseline, adapter).unwrap();
        let mut state = TuiState::new_for_runtime_selection_with_refresh(
            baseline.clone(),
            SelectionManifest::default(),
            "manifest.yaml".into(),
            "sdk-index.json".into(),
            "selected-offsets.rs".into(),
            capability,
        );
        assert!(rendered(&mut state).contains("Runtime refresh: A"));

        let refresh_id =
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-modal-test").unwrap();
        let mut modal = RuntimeRefreshModalState::new(refresh_id.clone());
        let record = candidate
            .runtime_discoveries
            .iter()
            .find(|record| record.id == crate::sdk_snapshot::RuntimeOffsetId::GWorld)
            .unwrap()
            .clone();
        assert!(modal.accept_event(RuntimeRefreshEvent {
            refresh_id: refresh_id.clone(),
            sequence: 1,
            item: RuntimeRefreshItem::Discovery(crate::sdk_snapshot::RuntimeOffsetId::GWorld),
            status: RuntimeRefreshStatus::Unique,
            progress: Some(
                crate::runtime_catalog_refresh::RuntimeRefreshProgress::new(1, 1).unwrap(),
            ),
            provisional_outcome: Some(
                crate::runtime_catalog_refresh::ProvisionalRuntimeOutcome::Discovery(record),
            ),
            diagnostic: "provisional GWorld".into(),
            elapsed: Duration::from_millis(1),
        }));
        assert!(!modal.accept_event(RuntimeRefreshEvent {
            refresh_id,
            sequence: 1,
            item: RuntimeRefreshItem::Stage(
                crate::runtime_catalog_refresh::RuntimeRefreshStage::Detached,
            ),
            status: RuntimeRefreshStatus::Detached,
            progress: None,
            provisional_outcome: None,
            diagnostic: "stale sequence".into(),
            elapsed: Duration::from_millis(2),
        }));
        state.runtime_refresh_modal = Some(modal);
        assert_eq!(&*state.index, &baseline);
        let progress = rendered(&mut state);
        assert!(progress.contains("Provisional only"));
        assert!(progress.contains("Typed projection"));
        assert!(progress.contains("SDK prerequisites:"));
    }

    #[test]
    fn refresh_summary_labels_opt_in_live_addresses_as_debug_only() {
        let baseline = refresh_baseline();
        let candidate = eager_fixture();
        let refresh_id =
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-debug-summary").unwrap();
        let record = candidate
            .runtime_discoveries
            .iter()
            .find(|record| record.id == crate::sdk_snapshot::RuntimeOffsetId::GWorld)
            .unwrap()
            .clone();
        let mut modal = RuntimeRefreshModalState::new(refresh_id.clone());
        assert!(modal.accept_event(RuntimeRefreshEvent {
            refresh_id: refresh_id.clone(),
            sequence: 1,
            item: RuntimeRefreshItem::Discovery(crate::sdk_snapshot::RuntimeOffsetId::GWorld,),
            status: RuntimeRefreshStatus::Unique,
            progress: Some(
                crate::runtime_catalog_refresh::RuntimeRefreshProgress::new(1, 1).unwrap(),
            ),
            provisional_outcome: Some(
                crate::runtime_catalog_refresh::ProvisionalRuntimeOutcome::Discovery(record),
            ),
            diagnostic: "GWorld selected one candidate".into(),
            elapsed: Duration::from_millis(5),
        }));
        modal.phase = RuntimeRefreshModalPhase::Summary;
        modal.outcome = Some(
            crate::runtime_catalog_refresh::RuntimeCatalogRefreshOutcome {
                refresh_id,
                terminal: RuntimeRefreshTerminal::Completed {
                    candidate: Box::new(candidate),
                    debug_candidates: Vec::new(),
                },
                detached: true,
                elapsed: Duration::from_millis(5),
            },
        );
        let mut state = TuiState::new_for_runtime_selection(
            baseline,
            SelectionManifest::default(),
            "manifest.yaml".into(),
        );
        state.runtime_refresh_modal = Some(modal);
        assert!(!rendered_at_size(&mut state, 140, 60).contains("DEBUG DIAGNOSTIC ONLY"));

        state.runtime_debug_candidates = vec![crate::sdk_snapshot::DiscoveryDebugCandidate {
            discovery: crate::sdk_snapshot::DiscoveryReference::Runtime(
                crate::sdk_snapshot::RuntimeOffsetId::GWorld,
            ),
            candidate_index: 0,
            storage_rva: Some(0x1234),
            steps: vec![crate::sdk_snapshot::DiscoveryDebugPointerStep {
                label: "Module::GWorld storage".into(),
                member_offset: None,
                raw_values: vec![0x0000_0001_2345_6780],
                raw_decoded_values: Vec::new(),
                xe_decoded_values: Vec::new(),
                selected_recipe: Some(
                    crate::sdk_snapshot::RuntimePointerRecipe::CurrentInvocationXe,
                ),
                selected_values: vec![0x0000_0001_2345_6780],
            }],
            accepted: true,
            rejection_predicates: Vec::new(),
        }];
        let summary = rendered_at_size(&mut state, 140, 60);
        assert!(summary.contains("DEBUG DIAGNOSTIC ONLY"), "{summary}");
        assert!(summary.contains("0x0000000123456780"), "{summary}");
        assert!(summary.contains("never saved or published"), "{summary}");
    }

    #[test]
    fn escape_cancels_refresh_detached_and_preserves_the_accepted_catalog() {
        let baseline = refresh_baseline();
        let adapter = crate::runtime_catalog_refresh::ScriptedRuntimeCatalogRefreshAdapter::new([
            crate::runtime_catalog_refresh::ScriptedRefreshAttempt {
                steps: vec![
                    crate::runtime_catalog_refresh::ScriptedRefreshStep::Event(
                        crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent::stage(
                            crate::runtime_catalog_refresh::RuntimeRefreshStage::Reattaching,
                            RuntimeRefreshStatus::Running,
                            "reattaching to captured PID",
                        ),
                    ),
                    crate::runtime_catalog_refresh::ScriptedRefreshStep::WaitForCancellation {
                        item: RuntimeRefreshItem::Discovery(
                            crate::sdk_snapshot::RuntimeOffsetId::GWorld,
                        ),
                        diagnostic: "bounded GWorld discovery".into(),
                    },
                ],
                terminal: RuntimeRefreshTerminal::Failed {
                    diagnostic: "unreachable scripted terminal".into(),
                    recapture_required: false,
                },
                detached: true,
            },
        ]);
        let capability = RuntimeRefreshCapability::new(&baseline, adapter).unwrap();
        let capability_probe = capability.clone();
        let mut state = TuiState::new_for_runtime_selection_with_refresh(
            baseline.clone(),
            SelectionManifest::default(),
            "manifest.yaml".into(),
            "sdk-index.json".into(),
            "selected-offsets.rs".into(),
            capability,
        );
        state.handle_key(KeyCode::Char('A'));
        for _ in 0..100_000 {
            state.poll_runtime_catalog_refresh();
            if state
                .runtime_refresh_modal
                .as_ref()
                .is_some_and(|modal| !modal.event_order.is_empty())
            {
                break;
            }
            std::thread::yield_now();
        }
        state.handle_key(KeyCode::Esc);
        drain_runtime_refresh(&mut state);

        assert_eq!(&*state.index, &baseline);
        assert!(!state.runtime_candidate_unsaved);
        assert!(!capability_probe.is_active());
        assert!(matches!(
            state
                .runtime_refresh_modal
                .as_ref()
                .and_then(|modal| modal.outcome.as_ref())
                .map(|outcome| &outcome.terminal),
            Some(RuntimeRefreshTerminal::Cancelled { .. })
        ));
        let summary = rendered(&mut state);
        assert!(summary.contains("DETACHED / live memory access ended"));
        assert!(summary.contains("cancelled"));
    }

    #[test]
    fn stale_refresh_failure_disables_attach_but_keeps_complete_recapture_available() {
        let baseline = refresh_baseline();
        let adapter = crate::runtime_catalog_refresh::ScriptedRuntimeCatalogRefreshAdapter::new([
            crate::runtime_catalog_refresh::ScriptedRefreshAttempt {
                steps: vec![crate::runtime_catalog_refresh::ScriptedRefreshStep::Event(
                    crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent::stage(
                        crate::runtime_catalog_refresh::RuntimeRefreshStage::Reattaching,
                        RuntimeRefreshStatus::Running,
                        "reattaching to captured PID",
                    ),
                )],
                terminal: RuntimeRefreshTerminal::Failed {
                    diagnostic: "captured PID now identifies a different process lifetime".into(),
                    recapture_required: true,
                },
                detached: true,
            },
        ]);
        let capability = RuntimeRefreshCapability::new(&baseline, adapter).unwrap();
        let mut state = TuiState::new_for_runtime_selection_with_refresh(
            baseline.clone(),
            SelectionManifest::default(),
            "manifest.yaml".into(),
            "sdk-index.json".into(),
            "selected-offsets.rs".into(),
            capability,
        );
        state.handle_key(KeyCode::Char('A'));
        drain_runtime_refresh(&mut state);

        assert_eq!(&*state.index, &baseline);
        assert!(state.runtime_refresh_capability.is_none());
        assert!(state.message.contains("complete SDK recapture required"));
        state.handle_key(KeyCode::Enter);
        let rendered = rendered(&mut state);
        assert!(rendered.contains("Runtime refresh: unavailable"));
        assert!(rendered.contains("Recapture: R"));
    }

    #[test]
    fn completed_refreshes_save_publish_replace_whole_epochs_and_discard_exactly() {
        let root = std::env::temp_dir().join(format!(
            "dumper_refresh_tui_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let baseline = refresh_baseline();
        let first = refresh_candidate();
        let mut second = refresh_candidate();
        let actors_for_gc = second
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == crate::sdk_snapshot::RuntimeOffsetId::ActorsForGc)
            .unwrap();
        actors_for_gc.outcome = crate::sdk_snapshot::DiscoveryOutcome::Unsupported {
            diagnostic: "new refresh omitted ActorsForGC".into(),
        };
        actors_for_gc.accounting = crate::sdk_snapshot::CandidateAccounting {
            examined: 0,
            viable: 0,
            accepted: 0,
        };
        actors_for_gc.path = None;
        actors_for_gc.anchors.clear();
        actors_for_gc.validations.clear();
        second.runtime_target_outcomes = crate::live_capture::build_target_outcomes(&second);
        second.verify_eager_runtime_accounting().unwrap_err();
        second.bind_runtime_refresh_epoch(
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-second-fixture").unwrap(),
        );
        second.verify_eager_runtime_accounting().unwrap();
        second.runtime_refresh_id = None;
        for discovery in &mut second.runtime_discoveries {
            discovery.runtime_refresh_id = None;
        }
        for outcome in &mut second.runtime_target_outcomes {
            outcome.runtime_refresh_id = None;
        }

        let adapter = crate::runtime_catalog_refresh::ScriptedRuntimeCatalogRefreshAdapter::new([
            refresh_attempt(first),
            refresh_attempt(second),
        ]);
        let capability = RuntimeRefreshCapability::new(&baseline, adapter).unwrap();
        let index_path = root.join("sdk-index.json");
        baseline.write_index(&index_path).unwrap();
        let manifest_path = root.join("manifest.yaml");
        let rust_path = root.join("selected-offsets.rs");
        let mut state = TuiState::new_for_runtime_selection_with_refresh(
            baseline,
            SelectionManifest::default(),
            manifest_path.clone(),
            index_path.clone(),
            rust_path.clone(),
            capability,
        );

        state.handle_key(KeyCode::Char('A'));
        drain_runtime_refresh(&mut state);
        let first_id = state.index.runtime_refresh_id.clone().unwrap();
        assert!(state.runtime_candidate_unsaved);
        assert!(rendered_at_size(&mut state, 96, 28).contains("detached evidence summary"));
        state.handle_key(KeyCode::Enter);
        state.request_quit();
        assert!(state.quit_confirmation);
        state.quit_confirmation = false;

        state.handle_key(KeyCode::Char('s'));
        drive_save_progress(&mut state);
        assert!(!state.runtime_candidate_unsaved);
        assert_eq!(
            SdkSnapshot::load(&index_path)
                .unwrap()
                .runtime_refresh_id
                .as_ref(),
            Some(&first_id)
        );
        assert!(crate::offset_generator::load_manifest(&manifest_path).is_ok());

        state.handle_key(KeyCode::Char('X'));
        drive_save_progress(&mut state);
        let published = crate::selected_publication::load_provenance(
            &crate::selected_publication::provenance_path_for(&rust_path),
        )
        .unwrap();
        assert_eq!(published.runtime_refresh_id.as_ref(), Some(&first_id));
        assert!(crate::selected_publication::report_path_for(&rust_path).is_file());
        assert!(crate::selected_publication::runtime_sdk_path_for(&rust_path).is_file());

        state.handle_key(KeyCode::Char('A'));
        drain_runtime_refresh(&mut state);
        let second_id = state.index.runtime_refresh_id.clone().unwrap();
        assert_ne!(first_id, second_id);
        let second_actors_for_gc = state
            .index
            .runtime_discoveries
            .iter()
            .find(|record| record.id == crate::sdk_snapshot::RuntimeOffsetId::ActorsForGc)
            .unwrap();
        assert!(matches!(
            second_actors_for_gc.outcome,
            crate::sdk_snapshot::DiscoveryOutcome::Unsupported { .. }
        ));
        assert!(second_actors_for_gc.outcome.value().is_none());
        state.handle_key(KeyCode::Enter);
        state.handle_key(KeyCode::Char('D'));
        assert_eq!(state.index.runtime_refresh_id.as_ref(), Some(&first_id));
        assert!(!state.runtime_candidate_unsaved);

        let _ = std::fs::remove_dir_all(root);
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
            directory.join("manifest.yaml"),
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
        let manifest_path = directory.join("manifest.yaml");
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
        assert!(decoder_screen.contains("~DecodeNameIndex"));
        assert!(decoder_screen.contains("[R]"));
        assert!(decoder_screen.contains("fn"));
        assert!(decoder_screen.contains("Stable catalog identity: DecryptNameIndex"));
        assert!(!decoder_screen.contains("function/recipe"));
        state.active_pane = Pane::Details;
        state.handle_key(KeyCode::Char('z'));
        let decoder_details = rendered(&mut state);
        assert!(decoder_details.contains("DecryptNameIndex -> DecodeNameIndex (override)"));
        state.handle_key(KeyCode::Char('z'));
        state.active_pane = Pane::Saved;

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
        assert!(screen.contains("[ ]"));
        assert!(screen.contains("ACTOR_LOCATION"));
        assert!(screen.contains("const"));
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
        assert!(before.contains("[R]"));
        assert!(before.contains("DecryptNameIndex"));
        assert!(before.contains("fn"));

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
        state.handle_key(KeyCode::Char('o'));
        state.handle_key(KeyCode::Down);
        state.handle_key(KeyCode::Enter);
        state.handle_key(KeyCode::Char('O'));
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
        rendered_at_size(state, 120, 34)
    }

    fn rendered_at_size(state: &mut TuiState, width: u16, height: u16) -> String {
        state.browser.select_rank(state.browser_selection);
        let backend = ratatui::backend::TestBackend::new(width, height);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, state)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|row| {
                (0..width)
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

    fn catalog_fixture() -> TuiState {
        let mut state = state();
        state.manifest.layout.add_group("Review".into()).unwrap();
        state
            .manifest
            .layout
            .add_group("界界界界界界界界界界".into())
            .unwrap();
        select(&mut state, "Location");
        for alias in [
            "ITEM_10",
            "ITEM_2",
            "ZERO_VALUE",
            "MISSING_VALUE",
            "AMB_VALUE",
            "UNSUP_VALUE",
            "INVALID_VALUE",
        ] {
            state.add_selected_with_alias(alias.into()).unwrap();
            state
                .manifest
                .layout
                .assign_to_group(alias, "Review")
                .unwrap();
        }
        state
            .add_selected_with_alias(
                "THIS_IS_A_VERY_LONG_SELECTED_OFFSET_ALIAS_FOR_HORIZONTAL_SCROLLING".into(),
            )
            .unwrap();
        state
            .manifest
            .layout
            .assign_to_group(crate::selected_layout::DECRYPT_NAME_INDEX, "Review")
            .unwrap();
        state
            .manifest
            .layout
            .set_output_name("ITEM_10", "RENAMED_10".into())
            .unwrap();
        state
            .manifest
            .layout
            .set_enabled(
                "ITEM_2",
                false,
                &state.manifest.required_output_symbols().unwrap(),
            )
            .unwrap();
        let resolution = |state: &mut TuiState,
                          name: &str,
                          status: crate::offset_generator::SelectionStatus,
                          value: Option<u64>| {
            let index = state
                .manifest
                .reflection
                .iter()
                .position(|entry| entry.name == name)
                .unwrap();
            state.resolutions[index].status = status;
            state.resolutions[index].current_offset = value;
        };
        use crate::offset_generator::SelectionStatus;
        resolution(&mut state, "ITEM_10", SelectionStatus::New, Some(0x10));
        resolution(&mut state, "ITEM_2", SelectionStatus::New, Some(2));
        resolution(&mut state, "ZERO_VALUE", SelectionStatus::New, Some(0));
        resolution(&mut state, "MISSING_VALUE", SelectionStatus::Missing, None);
        resolution(&mut state, "AMB_VALUE", SelectionStatus::Ambiguous, None);
        resolution(
            &mut state,
            "UNSUP_VALUE",
            SelectionStatus::Unsupported,
            None,
        );
        resolution(&mut state, "INVALID_VALUE", SelectionStatus::Invalid, None);
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "ITEM_10"),
        );
        state.dirty = false;
        state
    }

    fn preview_catalog_sort(
        state: &mut TuiState,
        field_index: usize,
        secondary: bool,
        all_groups: bool,
    ) {
        state.handle_key(KeyCode::Char('o'));
        assert!(matches!(state.input_mode, InputMode::CatalogSort(_)));
        for _ in 0..field_index {
            state.handle_key(KeyCode::Down);
        }
        if secondary {
            state.handle_key(KeyCode::Right);
        }
        if all_groups {
            state.handle_key(KeyCode::Tab);
        }
        state.handle_key(KeyCode::Enter);
        assert!(matches!(state.input_mode, InputMode::Normal));
    }

    fn projected_group_items(state: &TuiState, group: &str) -> Vec<String> {
        state
            .layout_rows()
            .into_iter()
            .filter_map(|row| match row {
                LayoutRow::Item {
                    group_index, name, ..
                } if state.manifest.layout.groups[group_index].name == group => Some(name),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn responsive_catalog_table_keeps_sticky_columns_markers_and_safe_degradation() {
        let mut state = catalog_fixture();
        let manifest = state.manifest.clone();
        state.zoomed_pane = Some(Pane::Saved);
        state.saved_top = 0;

        let wide = rendered_at_size(&mut state, 70, 60);
        assert!(wide.contains("State"));
        assert!(wide.contains("Name"));
        assert!(wide.contains("Kind"));
        assert!(wide.contains("Value"));
        assert!(wide.contains("Issue"));
        assert!(wide.contains("[L]"));
        assert!(wide.contains("[R]"));
        assert!(wide.contains("[x]"));
        assert!(wide.contains("[ ]"));
        assert!(wide.contains("~RENAMED_10"));
        assert!(wide.contains("0x10"));
        assert!(wide.contains("0x0"));
        assert!(wide.contains("MISS"));
        assert!(wide.contains("AMB"));
        assert!(wide.contains("UNSUP"));
        assert!(wide.contains("INVALID"));
        assert!(wide.contains("BLOCKED"));
        assert!(wide.contains('—'));
        assert!(wide.contains('…'));
        assert!(
            !wide.contains("THIS_IS_A_VERY_LONG_SELECTED_OFFSET_ALIAS_FOR_HORIZONTAL_SCROLLING")
        );

        state.saved_top = 8;
        let scrolled = rendered_at_size(&mut state, 100, 34);
        assert!(scrolled.contains("State"));
        assert!(scrolled.contains("Name"));
        assert!(scrolled.contains("Issue"));
        assert!(scrolled.contains('↑'));
        assert!(scrolled.contains('║') || scrolled.contains('█'));

        let medium = rendered_at_size(&mut state, 31, 34);
        assert!(medium.contains("State"));
        assert!(!medium.contains("Kind"));
        assert!(medium.contains("Value"));
        assert!(medium.contains("Issue"));

        let narrow = rendered_at_size(&mut state, 25, 34);
        assert!(narrow.contains("State"));
        assert!(!narrow.contains("Kind"));
        assert!(!narrow.contains("Value"));
        assert!(narrow.contains("Issue"));

        let unusable_zoom = rendered_at_size(&mut state, 19, 34);
        assert!(unusable_zoom.contains("Widen"));

        state.zoomed_pane = None;
        let unusable_split = rendered_at_size(&mut state, 45, 34);
        assert!(unusable_split.contains("Press z to zoom"));
        assert_eq!(state.manifest, manifest);
        assert!(!state.dirty);
    }

    #[test]
    fn sticky_catalog_header_mouse_hit_testing_and_wheel_use_body_rows() {
        let mut state = catalog_fixture();
        state.zoomed_pane = Some(Pane::Saved);
        rendered_at_size(&mut state, 100, 24);
        let manifest = state.manifest.clone();
        let original_anchor = state.layout_selection.clone();
        let original_selection = state.saved_selection;
        state.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
            column: state.saved_area.x + 2,
            row: state.saved_area.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(state.saved_selection, original_selection);
        assert_eq!(state.layout_selection, original_anchor);

        state.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
            column: state.saved_area.x + 2,
            row: state.saved_area.y + 4,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(state.saved_selection, state.saved_top + 2);
        assert_eq!(
            state.layout_selection,
            state.selected_layout_row().map(|row| row.anchor())
        );
        let clicked = state.saved_selection;
        state.handle_mouse(MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: state.saved_area.x + 2,
            row: state.saved_area.y + 4,
            modifiers: KeyModifiers::NONE,
        });
        assert!(state.saved_selection >= clicked);
        assert_eq!(state.manifest, manifest);
        assert!(!state.dirty);

        let mut split = catalog_fixture();
        rendered_at_size(&mut split, 120, 34);
        let split_anchor = split.layout_selection.clone();
        split.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
            column: split.saved_area.x + 2,
            row: split.saved_area.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(split.layout_selection, split_anchor);
        split.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
            column: split.saved_area.x + 2,
            row: split.saved_area.y + 3,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(split.saved_selection, split.saved_top + 1);
        let split_clicked = split.saved_selection;
        split.handle_mouse(MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: split.saved_area.x + 2,
            row: split.saved_area.y + 3,
            modifiers: KeyModifiers::NONE,
        });
        assert!(split.saved_selection >= split_clicked);
        assert!(!split.dirty);
    }

    #[test]
    fn pane_zoom_cycles_all_surfaces_retains_viewports_header_actions_and_overlays() {
        let mut state = catalog_fixture();
        let manifest = state.manifest.clone();
        state.browser_horizontal_scroll = 3;
        state.saved_horizontal_scroll = 4;
        state.details_horizontal_scroll = 5;
        state.active_pane = Pane::Browser;
        state.handle_key(KeyCode::Char('z'));
        let browser = rendered(&mut state);
        assert_eq!(state.zoomed_pane, Some(Pane::Browser));
        assert!(browser.contains("TslGame: DETACHED"));
        assert!(browser.contains("SDK declaration tree"));
        assert!(!browser.contains("Details · value"));
        assert!(browser.contains("z split"));

        state.handle_key(KeyCode::Tab);
        let catalog = rendered(&mut state);
        assert_eq!(state.zoomed_pane, Some(Pane::Saved));
        assert!(catalog.contains("Offset Catalog"));
        assert!(catalog.contains("Kind"));
        assert!(!catalog.contains("SDK declaration tree"));

        state.handle_key(KeyCode::Tab);
        let details = rendered(&mut state);
        assert_eq!(state.zoomed_pane, Some(Pane::Details));
        assert!(details.contains("Details · value"));
        assert!(details.contains("catalog identity: ITEM_10"));

        state.show_notice("Fixture notice", "overlay remains above zoom");
        let overlay = rendered(&mut state);
        assert!(overlay.contains("Fixture notice"));
        assert!(overlay.contains("overlay remains above zoom"));
        state.handle_key(KeyCode::Esc);
        assert_eq!(state.zoomed_pane, Some(Pane::Details));
        state.handle_key(KeyCode::Char('z'));
        assert_eq!(state.zoomed_pane, None);
        assert_eq!(state.active_pane, Pane::Details);
        assert_eq!(state.browser_horizontal_scroll, 3);
        assert_eq!(state.saved_horizontal_scroll, 4);
        assert_eq!(state.details_horizontal_scroll, 5);
        assert_eq!(state.manifest, manifest);
        assert!(!state.dirty);
    }

    #[test]
    fn bulk_folding_uses_parent_headers_and_never_persists_or_dirties() {
        let mut state = catalog_fixture();
        let manifest = state.manifest.clone();
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "ITEM_2"),
        );
        state.handle_key(KeyCode::Char('-'));
        assert_eq!(
            state.collapsed_layout_groups.len(),
            state.manifest.layout.groups.len()
        );
        assert!(matches!(
            state.selected_layout_row(),
            Some(LayoutRow::Group { name, .. }) if name == "Review"
        ));
        let collapsed = rendered(&mut state);
        assert!(collapsed.contains("[Review] (8)"));
        assert!(!collapsed.contains("ITEM_2"));

        state.handle_key(KeyCode::Char('+'));
        assert!(state.collapsed_layout_groups.is_empty());
        assert!(matches!(
            state.selected_layout_row(),
            Some(LayoutRow::Group { name, .. }) if name == "Review"
        ));
        state.saved_top = state.saved_selection;
        assert!(rendered(&mut state).contains("ITEM_2"));

        state.active_pane = Pane::Browser;
        state.handle_key(KeyCode::Char('-'));
        assert!(state.message.contains("focused Offset Catalog Layout"));
        assert_eq!(state.manifest, manifest);
        assert!(!state.dirty);
    }

    #[test]
    fn catalog_filter_matches_identity_emitted_name_and_group_then_restores_context() {
        let mut state = catalog_fixture();
        let manifest = state.manifest.clone();
        state.collapsed_layout_groups.insert("Review".into());
        focus_layout_row(&mut state, |row| {
            matches!(
                row,
                LayoutRow::Item { name, .. }
                    if name == "THIS_IS_A_VERY_LONG_SELECTED_OFFSET_ALIAS_FOR_HORIZONTAL_SCROLLING"
            )
        });
        let original_selection = state.layout_selection.clone();
        rendered(&mut state);
        let original_top = state.saved_top;

        state.handle_key(KeyCode::Char('/'));
        for character in "item_2".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        assert_eq!(state.catalog_filter, "item_2");
        assert!(state.collapsed_layout_groups.contains("Review"));
        assert_eq!(projected_group_items(&state, "Review"), ["ITEM_2"]);
        assert!(rendered(&mut state).contains("[Review] (1/8)"));
        assert!(state.selected_layout_row().is_some());

        state.handle_key(KeyCode::Esc);
        assert!(state.catalog_filter.is_empty());
        assert!(state.collapsed_layout_groups.contains("Review"));
        assert_eq!(state.layout_selection, original_selection);
        assert_eq!(state.saved_top, original_top);

        state.collapsed_layout_groups.remove("Review");
        state.handle_key(KeyCode::Char('/'));
        for character in "renamed_10".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        assert_eq!(projected_group_items(&state, "Review"), ["ITEM_10"]);
        state.handle_key(KeyCode::Esc);

        state.handle_key(KeyCode::Char('/'));
        for character in "review".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        assert_eq!(projected_group_items(&state, "Review").len(), 8);
        assert_eq!(
            state
                .layout_rows()
                .iter()
                .filter(|row| matches!(row, LayoutRow::Group { .. }))
                .count(),
            1
        );
        state.handle_key(KeyCode::Esc);

        state.handle_key(KeyCode::Char('/'));
        for character in "does-not-exist".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        assert!(state.layout_rows().is_empty());
        assert!(rendered(&mut state).contains("no Offset Catalog rows match"));
        state.handle_key(KeyCode::Esc);

        state.active_pane = Pane::Browser;
        state.handle_key(KeyCode::Char('/'));
        assert!(matches!(state.input_mode, InputMode::Search(_)));
        state.handle_key(KeyCode::Esc);
        state.active_pane = Pane::Details;
        state.handle_key(KeyCode::Char('/'));
        assert!(state.message.contains("focused Offset Catalog Layout"));
        state.active_pane = Pane::Saved;
        for view in [SavedView::Targets, SavedView::Evidence] {
            state.saved_view = view;
            state.handle_key(KeyCode::Char('/'));
            assert!(state.message.contains("focused Offset Catalog Layout"));
            assert!(matches!(state.input_mode, InputMode::Normal));
        }
        assert_eq!(state.manifest, manifest);
        assert!(!state.dirty);
    }

    #[test]
    fn catalog_filter_allows_row_local_edits_and_blocks_hidden_context_actions() {
        let mut state = catalog_fixture();
        state.handle_key(KeyCode::Char('o'));
        state.handle_key(KeyCode::Down);
        state.handle_key(KeyCode::Enter);
        assert!(state.catalog_sort_preview.is_some());
        state.handle_key(KeyCode::Char('/'));
        for character in "item_2".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Item { name, .. } if name == "ITEM_2"),
        );
        assert!(rendered(&mut state).contains("catalog identity: ITEM_2"));

        state.handle_key(KeyCode::Char('x'));
        assert!(state.manifest.layout.is_enabled("ITEM_2"));
        state.handle_key(KeyCode::Char('e'));
        for _ in 0.."ITEM_2".len() {
            state.handle_key(KeyCode::Backspace);
        }
        for character in "EDITED_ITEM_2".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        assert_eq!(state.manifest.layout.output_name("ITEM_2"), "EDITED_ITEM_2");
        state.handle_key(KeyCode::Char('m'));
        for character in "界".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        assert_eq!(
            state.group_containing_item("ITEM_2").unwrap().1,
            "界界界界界界界界界界"
        );

        let after_allowed = state.manifest.clone();
        for key in [
            KeyCode::Char(' '),
            KeyCode::Char('d'),
            KeyCode::Char('n'),
            KeyCode::Char('-'),
            KeyCode::Char('+'),
            KeyCode::Char('o'),
            KeyCode::Char('O'),
            KeyCode::Char('a'),
            KeyCode::Char('r'),
        ] {
            state.handle_key(key);
            assert_eq!(state.manifest, after_allowed);
            assert!(matches!(state.input_mode, InputMode::Normal));
        }
        assert!(state.catalog_sort_preview.is_some());
        assert!(state.message.contains("clear the Catalog filter"));

        focus_layout_row(
            &mut state,
            |row| matches!(row, LayoutRow::Group { name, .. } if name == "界界界界界界界界界界"),
        );
        for key in [KeyCode::Enter, KeyCode::Char('e'), KeyCode::Char('d')] {
            state.handle_key(key);
            assert_eq!(state.manifest, after_allowed);
            assert!(matches!(state.input_mode, InputMode::Normal));
            assert!(state.message.contains("clear the Catalog filter"));
        }
    }

    #[test]
    fn sort_catalog_popup_previews_every_field_direction_and_scope_without_mutation() {
        let mut state = catalog_fixture();
        state.zoomed_pane = Some(Pane::Saved);
        let persisted = state.manifest.clone();
        state.handle_key(KeyCode::Char('o'));
        let InputMode::CatalogSort(popup) = &state.input_mode else {
            panic!("Sort Catalog popup should be open");
        };
        assert_eq!(popup.field_index, 0);
        assert_eq!(popup.direction, CatalogSortDirection::Primary);
        assert!(!popup.all_groups);
        state.handle_key(KeyCode::Char('j'));
        state.handle_key(KeyCode::Char('k'));
        state.handle_key(KeyCode::Char('l'));
        state.handle_key(KeyCode::Char('h'));
        state.handle_key(KeyCode::Tab);
        let InputMode::CatalogSort(popup) = &state.input_mode else {
            panic!("Sort Catalog popup should remain open");
        };
        assert_eq!(popup.field_index, 0);
        assert_eq!(popup.direction, CatalogSortDirection::Primary);
        assert!(popup.all_groups);
        state.handle_key(KeyCode::Esc);
        assert!(matches!(state.input_mode, InputMode::Normal));
        assert!(state.catalog_sort_preview.is_none());

        for field_index in 0..CatalogSortField::ALL.len() {
            for secondary in [false, true] {
                preview_catalog_sort(&mut state, field_index, secondary, false);
                let preview = state.catalog_sort_preview.clone().unwrap();
                assert_eq!(preview.field, CatalogSortField::ALL[field_index]);
                assert_eq!(
                    preview.direction,
                    if secondary {
                        CatalogSortDirection::Secondary
                    } else {
                        CatalogSortDirection::Primary
                    }
                );
                let screen = rendered(&mut state);
                assert!(screen.contains(preview.field.label()));
                assert!(
                    screen.contains(preview.field.direction_labels()[preview.direction.index()])
                );
                assert_eq!(state.manifest, persisted);
                assert!(!state.dirty);
                state.handle_key(KeyCode::Esc);
                assert!(state.catalog_sort_preview.is_none());
            }
        }

        preview_catalog_sort(&mut state, 2, false, false);
        let natural = projected_group_items(&state, "Review");
        assert!(
            natural.iter().position(|name| name == "ITEM_2").unwrap()
                < natural.iter().position(|name| name == "ITEM_10").unwrap()
        );
        state.handle_key(KeyCode::Esc);

        let layout_order = projected_group_items(&state, "Review");
        preview_catalog_sort(&mut state, 0, true, false);
        assert_eq!(
            projected_group_items(&state, "Review"),
            layout_order.iter().rev().cloned().collect::<Vec<_>>()
        );
        state.handle_key(KeyCode::Esc);

        let stable_order = projected_group_items(&state, "Review");
        preview_catalog_sort(&mut state, 3, false, false);
        let enabled_first = projected_group_items(&state, "Review");
        assert_eq!(enabled_first.last().map(String::as_str), Some("ITEM_2"));
        assert_eq!(
            &enabled_first[..enabled_first.len() - 1],
            stable_order
                .iter()
                .filter(|name| name.as_str() != "ITEM_2")
                .cloned()
                .collect::<Vec<_>>()
                .as_slice()
        );
        state.handle_key(KeyCode::Esc);
        preview_catalog_sort(&mut state, 3, true, false);
        assert_eq!(
            projected_group_items(&state, "Review")
                .first()
                .map(String::as_str),
            Some("ITEM_2")
        );
        state.handle_key(KeyCode::Esc);

        preview_catalog_sort(&mut state, 4, false, false);
        let const_first = projected_group_items(&state, "Review");
        assert_eq!(
            const_first.last().map(String::as_str),
            Some(crate::selected_layout::DECRYPT_NAME_INDEX)
        );
        assert_eq!(
            &const_first[..const_first.len() - 1],
            stable_order
                .iter()
                .filter(|name| name.as_str() != crate::selected_layout::DECRYPT_NAME_INDEX)
                .cloned()
                .collect::<Vec<_>>()
                .as_slice()
        );
        state.handle_key(KeyCode::Esc);
        preview_catalog_sort(&mut state, 4, true, false);
        assert_eq!(
            projected_group_items(&state, "Review")
                .first()
                .map(String::as_str),
            Some(crate::selected_layout::DECRYPT_NAME_INDEX)
        );
        state.handle_key(KeyCode::Esc);

        let mut emitted_tie = catalog_fixture();
        emitted_tie
            .manifest
            .layout
            .item_settings
            .entry("ITEM_10".into())
            .or_default()
            .output_name = Some("SAME".into());
        emitted_tie
            .manifest
            .layout
            .item_settings
            .entry("ITEM_2".into())
            .or_default()
            .output_name = Some("same".into());
        preview_catalog_sort(&mut emitted_tie, 1, false, false);
        let tie_order = projected_group_items(&emitted_tie, "Review");
        assert!(
            tie_order.iter().position(|name| name == "ITEM_2").unwrap()
                < tie_order.iter().position(|name| name == "ITEM_10").unwrap()
        );

        for secondary in [false, true] {
            preview_catalog_sort(&mut state, 5, secondary, false);
            let projected = projected_group_items(&state, "Review");
            let first_absent = projected
                .iter()
                .position(|name| state.layout_item_value(name).is_none())
                .unwrap();
            assert!(
                projected[first_absent..]
                    .iter()
                    .all(|name| state.layout_item_value(name).is_none())
            );
            state.handle_key(KeyCode::Esc);
        }

        preview_catalog_sort(&mut state, 6, true, false);
        assert_eq!(
            projected_group_items(&state, "Review")
                .first()
                .map(String::as_str),
            Some("INVALID_VALUE")
        );
        state.handle_key(KeyCode::Esc);
        preview_catalog_sort(&mut state, 7, false, false);
        assert_eq!(
            projected_group_items(&state, "Review")
                .first()
                .map(String::as_str),
            Some(crate::selected_layout::DECRYPT_NAME_INDEX)
        );
        state.handle_key(KeyCode::Esc);

        let groups = state
            .manifest
            .layout
            .groups
            .iter()
            .map(|group| group.name.clone())
            .collect::<Vec<_>>();
        preview_catalog_sort(&mut state, 2, false, true);
        assert!(matches!(
            state.catalog_sort_preview.as_ref().unwrap().scope,
            CatalogSortScope::AllGroups
        ));
        assert_eq!(
            state
                .layout_rows()
                .iter()
                .filter_map(|row| match row {
                    LayoutRow::Group { name, .. } => Some(name.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            groups
        );
        assert_eq!(state.manifest, persisted);
        assert!(!state.dirty);
    }

    #[test]
    fn catalog_sort_application_is_confirmed_atomic_noop_aware_and_filter_safe() {
        let mut state = catalog_fixture();
        let original = state.manifest.clone();
        state.handle_key(KeyCode::Char('O'));
        assert!(state.message.contains("no Catalog sort preview"));
        assert_eq!(state.manifest, original);
        assert!(!state.dirty);

        preview_catalog_sort(&mut state, 0, false, false);
        state.handle_key(KeyCode::Char('O'));
        assert!(state.catalog_sort_preview.is_none());
        assert!(!state.dirty);
        assert_eq!(state.manifest, original);

        preview_catalog_sort(&mut state, 2, false, false);
        let selected_before = state.layout_selection.clone();
        let top_before = state.saved_top;
        state.active_pane = Pane::Details;
        state.handle_key(KeyCode::Char('O'));
        assert_eq!(state.manifest, original);
        assert!(state.catalog_sort_preview.is_some());
        assert!(state.message.contains("focused Offset Catalog Layout"));
        state.active_pane = Pane::Saved;
        state.handle_key(KeyCode::Char('O'));
        assert!(state.catalog_sort_preview.is_none());
        assert!(state.dirty);
        assert_eq!(state.layout_selection, selected_before);
        assert_eq!(state.saved_top, top_before);
        let current_applied = state.manifest.clone();
        assert_ne!(
            current_applied
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Review")
                .unwrap()
                .items,
            original
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Review")
                .unwrap()
                .items
        );
        for group in original
            .layout
            .groups
            .iter()
            .filter(|group| group.name != "Review")
        {
            assert_eq!(
                current_applied
                    .layout
                    .groups
                    .iter()
                    .find(|candidate| candidate.name == group.name)
                    .unwrap()
                    .items,
                group.items
            );
        }
        let mut normalized_current = current_applied.clone();
        normalized_current
            .layout
            .groups
            .iter_mut()
            .find(|group| group.name == "Review")
            .unwrap()
            .items = original
            .layout
            .groups
            .iter()
            .find(|group| group.name == "Review")
            .unwrap()
            .items
            .clone();
        assert_eq!(normalized_current, original);

        state.dirty = false;
        preview_catalog_sort(&mut state, 0, true, true);
        state.handle_key(KeyCode::Char('O'));
        let confirmation = rendered(&mut state);
        assert!(confirmation.contains("Apply Catalog sort to all groups?"));
        assert!(confirmation.contains("Affected Layout Groups"));
        let InputMode::ConfirmCatalogSort(confirmation_state) = &state.input_mode else {
            panic!("all-groups application should require confirmation");
        };
        assert!(confirmation_state.affected_groups > 0);
        assert!(confirmation_state.affected_rows > 0);
        assert!(confirmation.contains(&format!(
            "Affected Layout Groups: {}",
            confirmation_state.affected_groups
        )));
        assert!(confirmation.contains(&format!(
            "Affected item rows: {}",
            confirmation_state.affected_rows
        )));
        let before_cancel = state.manifest.clone();
        state.handle_key(KeyCode::Esc);
        assert_eq!(state.manifest, before_cancel);
        assert!(state.catalog_sort_preview.is_some());
        assert!(!state.dirty);

        state.handle_key(KeyCode::Char('O'));
        state.handle_key(KeyCode::Enter);
        assert!(state.catalog_sort_preview.is_none());
        assert!(state.dirty);
        let groups_after = state
            .manifest
            .layout
            .groups
            .iter()
            .map(|group| group.name.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            groups_after,
            original
                .layout
                .groups
                .iter()
                .map(|group| group.name.clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            groups_after.last().map(String::as_str),
            Some(UNASSIGNED_GROUP)
        );

        state.dirty = false;
        preview_catalog_sort(&mut state, 1, false, false);
        state.handle_key(KeyCode::Char('/'));
        for character in "item".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        let filtered = state.manifest.clone();
        state.handle_key(KeyCode::Char('O'));
        assert_eq!(state.manifest, filtered);
        assert!(state.catalog_sort_preview.is_some());
        assert!(!state.dirty);
        assert!(state.message.contains("clear the Catalog filter"));
        state.handle_key(KeyCode::Esc);
        state.handle_key(KeyCode::Esc);

        preview_catalog_sort(&mut state, 0, true, false);
        state.manifest.layout.item_settings.insert(
            "UNKNOWN_SETTING".into(),
            crate::selected_layout::SelectedOffsetItemSettings::default(),
        );
        let invalid = state.manifest.clone();
        let invalid_selection = state.layout_selection.clone();
        let invalid_top = state.saved_top;
        state.dirty = false;
        state.handle_key(KeyCode::Char('O'));
        assert_eq!(state.manifest, invalid);
        assert_eq!(state.layout_selection, invalid_selection);
        assert_eq!(state.saved_top, invalid_top);
        assert!(!state.dirty);
        assert!(state.catalog_sort_preview.is_some());
        assert!(
            state.message.contains("UNKNOWN_SETTING")
                || state
                    .message
                    .contains("validate complete sorted Offset Manifest candidate")
        );
    }

    #[test]
    fn applied_sort_saves_order_but_never_serializes_transient_catalog_state() {
        let mut state = catalog_fixture();
        let root = std::env::temp_dir().join(format!(
            "dumper-responsive-catalog-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        state.manifest_path = root.join("manifest.yaml");
        state.output_path = root.join("offsets.rs");
        preview_catalog_sort(&mut state, 2, false, false);
        state.handle_key(KeyCode::Char('O'));
        let applied = state.manifest.layout.clone();
        state.collapsed_layout_groups.insert("Review".into());
        state.zoomed_pane = Some(Pane::Saved);
        state.saved_horizontal_scroll = 12;
        state.handle_key(KeyCode::Char('/'));
        for character in "item".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        state.handle_key(KeyCode::Char('s'));
        drive_save_progress(&mut state);

        let loaded = crate::offset_generator::load_manifest(&state.manifest_path).unwrap();
        assert_eq!(loaded.layout, applied);
        let restored = TuiState::new(
            fixture(),
            loaded,
            state.manifest_path.clone(),
            state.output_path.clone(),
        );
        assert!(restored.catalog_filter.is_empty());
        assert!(restored.catalog_sort_preview.is_none());
        assert!(restored.collapsed_layout_groups.is_empty());
        assert!(restored.zoomed_pane.is_none());
        assert_eq!(restored.saved_horizontal_scroll, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn escape_unwinds_editor_filter_preview_and_zoom_before_quit() {
        let mut state = catalog_fixture();
        state.active_pane = Pane::Saved;
        state.handle_key(KeyCode::Char('z'));
        preview_catalog_sort(&mut state, 1, false, false);
        state.handle_key(KeyCode::Char('/'));
        for character in "item".chars() {
            state.handle_key(KeyCode::Char(character));
        }
        state.handle_key(KeyCode::Enter);
        state.handle_key(KeyCode::Char('/'));
        assert!(matches!(state.input_mode, InputMode::CatalogFilter(_)));

        state.handle_key(KeyCode::Esc);
        assert!(matches!(state.input_mode, InputMode::Normal));
        assert!(state.catalog_filter_active());
        assert!(state.catalog_sort_preview.is_some());
        assert_eq!(state.zoomed_pane, Some(Pane::Saved));

        state.handle_key(KeyCode::Esc);
        assert!(!state.catalog_filter_active());
        assert!(state.catalog_sort_preview.is_some());
        assert_eq!(state.zoomed_pane, Some(Pane::Saved));

        state.handle_key(KeyCode::Esc);
        assert!(state.catalog_sort_preview.is_none());
        assert_eq!(state.zoomed_pane, Some(Pane::Saved));

        state.handle_key(KeyCode::Esc);
        assert_eq!(state.zoomed_pane, None);
        assert!(!state.should_quit);

        state.handle_key(KeyCode::Esc);
        assert!(state.should_quit);
    }
}
