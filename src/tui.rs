use crate::offset_generator::{
    ReflectionSelection, ReflectionSelector, SelectionManifest, SelectionResolution,
    classify_manifest, save_manifest, suggested_alias, validate_alias,
};
use crate::runtime_selection::{RuntimeDiscoveryRequest, RuntimeDiscoveryTargetId};
use crate::sdk_snapshot::{AggregateIdentity, BoundaryKind, SdkSelector, SdkSnapshot};
use anyhow::Context;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use std::io::Stdout;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Browser,
    Saved,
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
    Alias { buffer: String, action: AliasAction },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserRow {
    pub selector: SdkSelector,
    pub cpp_type: String,
    pub offset: u32,
    pub size: u32,
    pub boundary: BoundaryKind,
    pub target: Option<AggregateIdentity>,
    pub inherited: bool,
}

impl BrowserRow {
    fn searchable(&self) -> String {
        format!(
            "{} {} {} {} {} 0x{:X} {}",
            self.selector.package,
            self.selector.owner_kind,
            self.selector.owner,
            self.selector.property,
            self.cpp_type,
            self.offset,
            self.offset
        )
        .to_ascii_lowercase()
    }
}

pub struct TuiState {
    index: SdkSnapshot,
    pub manifest: SelectionManifest,
    pub resolutions: Vec<SelectionResolution>,
    pub browser_rows: Vec<BrowserRow>,
    filtered_rows: Vec<usize>,
    search: String,
    current_owner: Option<AggregateIdentity>,
    breadcrumbs: Vec<SdkSelector>,
    accumulated_offset: u64,
    browser_selection: usize,
    saved_selection: usize,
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
        let resolutions = classify_manifest(&index, &manifest);
        let mut state = Self {
            index,
            manifest,
            resolutions,
            browser_rows: Vec::new(),
            filtered_rows: Vec::new(),
            search: String::new(),
            current_owner: None,
            breadcrumbs: Vec::new(),
            accumulated_offset: 0,
            browser_selection: 0,
            saved_selection: 0,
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

    pub fn selected_browser_row(&self) -> Option<&BrowserRow> {
        self.filtered_rows
            .get(self.browser_selection)
            .and_then(|index| self.browser_rows.get(*index))
    }

    fn active_path(&self) -> Option<Vec<SdkSelector>> {
        let mut path = self.breadcrumbs.clone();
        path.push(self.selected_browser_row()?.selector.clone());
        Some(path)
    }

    fn rebuild_browser(&mut self) {
        self.browser_rows.clear();
        let identities = if let Some(identity) = &self.current_owner {
            vec![identity.clone()]
        } else {
            self.index
                .aggregates()
                .map(|aggregate| aggregate.identity())
                .collect()
        };
        for identity in identities {
            for resolved in self.index.inherited_properties(&identity) {
                self.browser_rows.push(BrowserRow {
                    selector: SdkSelector {
                        package: resolved.aggregate.package.clone(),
                        owner_kind: resolved.aggregate.kind,
                        owner: resolved.aggregate.name.clone(),
                        property: resolved.property.name.clone(),
                    },
                    cpp_type: resolved.property.cpp_type.clone(),
                    offset: resolved.property.offset,
                    size: resolved.property.size,
                    boundary: resolved.property.normalized_type.boundary,
                    target: resolved.property.normalized_type.target.clone(),
                    inherited: resolved.aggregate.identity() != identity,
                });
            }
        }
        self.browser_rows.sort_by(|left, right| {
            (
                &left.selector.package,
                left.selector.owner_kind,
                &left.selector.owner,
                left.offset,
                &left.selector.property,
            )
                .cmp(&(
                    &right.selector.package,
                    right.selector.owner_kind,
                    &right.selector.owner,
                    right.offset,
                    &right.selector.property,
                ))
        });
        self.apply_filter();
    }

    fn apply_filter(&mut self) {
        self.filtered_rows = self
            .browser_rows
            .iter()
            .enumerate()
            .filter(|(_, row)| matches_query(row, &self.search))
            .map(|(index, _)| index)
            .collect();
        self.browser_selection = self
            .browser_selection
            .min(self.filtered_rows.len().saturating_sub(1));
    }

    fn refresh_resolutions(&mut self) {
        self.resolutions = classify_manifest(&self.index, &self.manifest);
        self.saved_selection = self
            .saved_selection
            .min(self.saved_item_count().saturating_sub(1));
    }

    #[cfg(test)]
    pub fn add_selected_with_alias(&mut self, alias: String) -> anyhow::Result<()> {
        let path = self.active_path().context("no SDK property is selected")?;
        self.add_path_with_alias(path, alias)
    }

    fn add_path_with_alias(&mut self, path: Vec<SdkSelector>, alias: String) -> anyhow::Result<()> {
        self.validate_unique_alias(&alias, None)?;
        self.manifest.reflection.push(ReflectionSelection {
            name: alias,
            selector: ReflectionSelector::ExactPath { path },
        });
        self.saved_selection = self.manifest.reflection.len() - 1;
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    pub fn rename_saved(&mut self, index: usize, alias: String) -> anyhow::Result<()> {
        self.validate_unique_alias(&alias, Some(index))?;
        self.manifest
            .reflection
            .get_mut(index)
            .context("saved selector index is out of range")?
            .name = alias;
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
        self.manifest.reflection.remove(index);
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    pub fn toggle_runtime_target(
        &mut self,
        target: RuntimeDiscoveryTargetId,
    ) -> anyhow::Result<()> {
        if !self.manifest.runtime_targets.remove(&target) {
            self.manifest.runtime_targets.insert(target);
        }
        self.manifest.runtime_request()?.validate()?;
        self.dirty = true;
        self.refresh_resolutions();
        Ok(())
    }

    pub fn toggle_local_player_compatibility(&mut self) {
        self.manifest.compatibility.local_player_alias =
            !self.manifest.compatibility.local_player_alias;
        self.dirty = true;
    }

    pub fn navigate_selected(&mut self) -> anyhow::Result<()> {
        let row = self
            .selected_browser_row()
            .cloned()
            .context("no SDK property is selected")?;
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
        self.current_owner = Some(target);
        self.browser_selection = 0;
        self.rebuild_browser();
        Ok(())
    }

    pub fn breadcrumb_back(&mut self) {
        if self.breadcrumbs.pop().is_none() {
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
        self.apply_filter();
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
            "saved manifest and generated {}",
            self.output_path.display()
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
                    "[{}] target {} | prerequisites: {} | aliases: {}{}",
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
                    }
                )
            })
            .collect()
    }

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

    fn saved_item_count(&self) -> usize {
        self.manifest.reflection.len() + self.automatic_lines().len()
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
        (self.saved_selection < self.manifest.reflection.len()).then_some(self.saved_selection)
    }

    fn selected_target(&self) -> Option<RuntimeDiscoveryTargetId> {
        let index = self
            .saved_selection
            .checked_sub(self.manifest.reflection.len())?;
        RuntimeDiscoveryTargetId::ALL.get(index).copied()
    }

    fn selected_compatibility(&self) -> bool {
        self.saved_selection == self.manifest.reflection.len() + RuntimeDiscoveryTargetId::ALL.len()
    }

    fn handle_key(&mut self, code: KeyCode) {
        match &mut self.input_mode {
            InputMode::Search(buffer) => match code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.search = buffer.clone();
                    self.input_mode = InputMode::Normal;
                    self.apply_filter();
                }
                KeyCode::Backspace => {
                    buffer.pop();
                    self.search = buffer.clone();
                    self.apply_filter();
                }
                KeyCode::Char(character) => {
                    buffer.push(character);
                    self.search = buffer.clone();
                    self.apply_filter();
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
            InputMode::Normal => self.handle_normal_key(code),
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
                    Pane::Saved => Pane::Browser,
                }
            }
            KeyCode::Up => match self.active_pane {
                Pane::Browser => self.browser_selection = self.browser_selection.saturating_sub(1),
                Pane::Saved => self.saved_selection = self.saved_selection.saturating_sub(1),
            },
            KeyCode::Down => match self.active_pane {
                Pane::Browser => {
                    self.browser_selection =
                        (self.browser_selection + 1).min(self.filtered_rows.len().saturating_sub(1))
                }
                Pane::Saved => {
                    self.saved_selection =
                        (self.saved_selection + 1).min(self.saved_item_count().saturating_sub(1))
                }
            },
            KeyCode::Char('/') => self.input_mode = InputMode::Search(self.search.clone()),
            KeyCode::Enter => {
                let result = self.navigate_selected();
                self.report(result);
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
                if let Some(index) = self.selected_saved_index() {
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
                }
            }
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

pub fn run(
    index: SdkSnapshot,
    manifest: SelectionManifest,
    manifest_path: PathBuf,
    output_path: PathBuf,
) -> anyhow::Result<()> {
    let mut terminal = TerminalSession::enter()?;
    let mut state = TuiState::new(index, manifest, manifest_path, output_path);
    while !state.should_quit {
        terminal.terminal.draw(|frame| draw(frame, &state))?;
        if let Event::Key(key) = event::read().context("read Offset Generator input")?
            && key.kind == KeyEventKind::Press
        {
            state.handle_key(key.code);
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
        terminal.terminal.draw(|frame| draw(frame, &state))?;
        if let Event::Key(key) = event::read().context("read Runtime Discovery selector input")?
            && key.kind == KeyEventKind::Press
        {
            state.handle_key(key.code);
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
        if let Err(error) = execute!(stdout, EnterAlternateScreen) {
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
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

fn draw(frame: &mut ratatui::Frame<'_>, state: &TuiState) {
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(5),
            Constraint::Length(5),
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
            "Search: {}\nPath: {}  accumulated: 0x{:X}",
            state.search, breadcrumb, state.accumulated_offset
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
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(areas[1]);
    draw_browser(frame, panes[0], state);
    draw_saved(frame, panes[1], state);
    let input = match &state.input_mode {
        InputMode::Normal => String::new(),
        InputMode::Search(value) => format!("search> {value}"),
        InputMode::Alias { buffer, .. } => format!("alias> {buffer}"),
    };
    frame.render_widget(
        Paragraph::new(format!(
            "Tab panes  / search  Enter inline  Backspace up  a add  r retarget  e rename  d remove  t toggle target/compat  s save-only  g save+continue/generate  q quit\n{}\n{}",
            input, state.message
        ))
        .wrap(Wrap { trim: true })
        .block(Block::default().borders(Borders::ALL).title("Actions")),
        areas[2],
    );
}

fn draw_browser(frame: &mut ratatui::Frame<'_>, area: Rect, state: &TuiState) {
    let capacity = area.height.saturating_sub(2) as usize;
    let start = state
        .browser_selection
        .saturating_sub(capacity.saturating_sub(1));
    let items = state
        .filtered_rows
        .iter()
        .enumerate()
        .skip(start)
        .take(capacity)
        .filter_map(|(visible_index, row_index)| {
            let row = state.browser_rows.get(*row_index)?;
            let reason = row
                .boundary
                .composition_block_reason()
                .unwrap_or("inline navigation enabled");
            let mut style = Style::default();
            if visible_index == state.browser_selection {
                style = style.bg(Color::Blue).add_modifier(Modifier::BOLD);
            }
            Some(ListItem::new(Line::from(vec![
                Span::styled(
                    format!(
                        "{} {}::{}::{} {} +0x{:X} size 0x{:X} {:?}{}",
                        row.selector.owner_kind,
                        row.selector.package,
                        row.selector.owner,
                        row.selector.property,
                        row.cpp_type,
                        row.offset,
                        row.size,
                        row.boundary,
                        if row.inherited { " inherited" } else { "" }
                    ),
                    style,
                ),
                Span::raw(format!(" — {reason}")),
            ])))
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
                .title("SDK browser"),
        ),
        area,
    );
}

fn draw_saved(frame: &mut ratatui::Frame<'_>, area: Rect, state: &TuiState) {
    let capacity = area.height.saturating_sub(2) as usize;
    let start = state
        .saved_selection
        .saturating_sub(capacity.saturating_sub(1));
    let mut items = state
        .manifest
        .reflection
        .iter()
        .zip(&state.resolutions)
        .enumerate()
        .map(|(index, (entry, resolution))| {
            let path = match &entry.selector {
                ReflectionSelector::ExactPath { path } => path
                    .iter()
                    .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
                    .collect::<Vec<_>>()
                    .join(" -> "),
                ReflectionSelector::SemanticAlias { selector } => format!(
                    "semantic {}::{} via {:?}",
                    selector.owner.package, selector.owner.owner, selector.runtime_validator
                ),
            };
            let current = resolution
                .current_offset
                .map_or_else(|| "—".into(), |value| format!("0x{value:X}"));
            let color = match resolution.status {
                crate::offset_generator::SelectionStatus::New => Color::Green,
                _ => Color::Red,
            };
            let style = if index == state.saved_selection {
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(color)
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "{} | reflection | {} | current {current} | {} | {path}",
                    entry.name,
                    resolution.status,
                    resolution.reason.as_deref().unwrap_or("")
                ),
                style,
            )))
        })
        .collect::<Vec<_>>();
    let selection_count = items.len();
    items.extend(
        state
            .automatic_lines()
            .into_iter()
            .enumerate()
            .map(|(automatic_index, line)| {
                let index = selection_count + automatic_index;
                let style = if index == state.saved_selection {
                    Style::default()
                        .bg(Color::Blue)
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::DarkGray)
                };
                ListItem::new(Line::from(Span::styled(line, style)))
            }),
    );
    let items = items
        .into_iter()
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
                .title("Selections + automatic read-only"),
        ),
        area,
    );
}

fn matches_query(row: &BrowserRow, query: &str) -> bool {
    let searchable = row.searchable();
    query.split_whitespace().all(|token| {
        let Some((field, value)) = token.split_once(':') else {
            return searchable.contains(&token.to_ascii_lowercase());
        };
        let value = value.to_ascii_lowercase();
        match field.to_ascii_lowercase().as_str() {
            "package" => row.selector.package.to_ascii_lowercase().contains(&value),
            "owner" => row.selector.owner.to_ascii_lowercase().contains(&value),
            "property" => row.selector.property.to_ascii_lowercase().contains(&value),
            "type" => row.cpp_type.to_ascii_lowercase().contains(&value),
            "offset" => {
                format!("0x{:X}", row.offset).to_ascii_lowercase() == value
                    || row.offset.to_string() == value
            }
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{
        AggregateKind, BoundaryKind, NormalizedType, SdkAggregate, SdkPackage, SdkProperty,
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
        SdkSnapshot {
            schema_version: crate::sdk_snapshot::SDK_INDEX_SCHEMA_VERSION,
            provenance,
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
        }
    }

    fn state() -> TuiState {
        TuiState::new(
            fixture(),
            SelectionManifest::default(),
            "manifest.toml".into(),
            "offsets.rs".into(),
        )
    }

    fn select(state: &mut TuiState, property: &str) {
        state.browser_selection = state
            .filtered_rows
            .iter()
            .position(|index| state.browser_rows[*index].selector.property == property)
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
        assert_eq!(state.filtered_rows.len(), 1);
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
        for _ in 0..lines.len() + 2 {
            state.handle_normal_key(KeyCode::Down);
        }
        assert_eq!(state.saved_selection, lines.len() - 1);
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
        state.save_only().unwrap();
        assert!(manifest_path.exists());
        state.save_generate().unwrap();

        let generated = std::fs::read_to_string(&output_path).unwrap();
        assert!(generated.contains("pub const ACTOR_LOCATION: u64 = 0x20;"));
        assert!(generated.ends_with('\n'));
        let _ = std::fs::remove_dir_all(directory);
    }
}
