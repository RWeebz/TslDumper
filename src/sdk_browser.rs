use crate::canonical_names::CanonicalDisplayProjection;
use crate::canonical_names::CanonicalIdentity;
use crate::sdk_snapshot::{
    AggregateIdentity, AggregateKind, BoundaryKind, SdkDeclarationIdentity,
    SdkDeclarationRelationship, SdkDeclarationRelationshipKind, SdkEnumIdentity, SdkEnumReference,
    SdkEnumReferenceOutcome, SdkFunction, SdkFunctionIdentity, SdkPropertyIdentity, SdkSelector,
    SdkSnapshot,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const VIEW_OVERSCAN: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, clap::ValueEnum)]
pub enum DeclarationKind {
    Class,
    Struct,
    Enum,
    Property,
    Function,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BrowserSort {
    Declaration,
    Name,
    Offset,
    Type,
}

impl DeclarationKind {
    pub const ALL: [Self; 5] = [
        Self::Class,
        Self::Struct,
        Self::Enum,
        Self::Property,
        Self::Function,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindScope {
    kinds: BTreeSet<DeclarationKind>,
}

impl Default for KindScope {
    fn default() -> Self {
        Self::all()
    }
}

impl KindScope {
    pub fn all() -> Self {
        Self::from_kinds(DeclarationKind::ALL)
    }

    pub fn from_kinds(kinds: impl IntoIterator<Item = DeclarationKind>) -> Self {
        Self {
            kinds: kinds.into_iter().collect(),
        }
    }

    pub fn contains(&self, kind: DeclarationKind) -> bool {
        self.kinds.contains(&kind)
    }

    pub fn is_all(&self) -> bool {
        self.kinds.len() == DeclarationKind::ALL.len()
            && DeclarationKind::ALL
                .into_iter()
                .all(|kind| self.contains(kind))
    }

    pub fn iter(&self) -> impl Iterator<Item = DeclarationKind> + '_ {
        self.kinds.iter().copied()
    }

    pub fn toggle(&mut self, kind: DeclarationKind) {
        if !self.kinds.remove(&kind) {
            self.kinds.insert(kind);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BrowserIdentity {
    PackagePath(Vec<String>),
    ExactPackage(String),
    Aggregate(AggregateIdentity),
    Enum(SdkEnumIdentity),
    Property {
        browsed: AggregateIdentity,
        owner: AggregateIdentity,
        name: String,
        offset: u32,
        declaration_index: u32,
    },
    Function {
        browsed: AggregateIdentity,
        identity: SdkFunctionIdentity,
        declaration_index: u32,
    },
    EnumVariant {
        enumeration: SdkEnumIdentity,
        name: String,
        value: i64,
        declaration_index: u32,
    },
    Metaclass(AggregateIdentity),
    Relationship {
        source: SdkDeclarationIdentity,
        kind: SdkDeclarationRelationshipKind,
        ordinal: usize,
    },
    DeclarationSection {
        browsed: AggregateIdentity,
        owner: AggregateIdentity,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserRowKind {
    PackagePath {
        raw_packages: Vec<String>,
    },
    ExactPackage {
        raw_package: String,
    },
    Aggregate {
        identity: AggregateIdentity,
    },
    Enum {
        identity: SdkEnumIdentity,
    },
    Metaclass {
        owner: AggregateIdentity,
        name: String,
    },
    Relationship {
        relationship: SdkDeclarationRelationship,
    },
    DeclarationSection {
        browsed: AggregateIdentity,
        owner: AggregateIdentity,
        inheritance_distance: usize,
        ancestor_chain: Vec<AggregateIdentity>,
    },
    Property {
        selector: SdkSelector,
        owner: AggregateIdentity,
        name: String,
        display_name: String,
        cpp_type: String,
        offset: u32,
        declaration_index: u32,
        size: u32,
        boundary: BoundaryKind,
        target: Option<AggregateIdentity>,
        enum_reference: Option<SdkEnumReference>,
        inheritance_distance: usize,
        ancestor_chain: Vec<AggregateIdentity>,
    },
    Function {
        identity: SdkFunctionIdentity,
        display_name: String,
        function: SdkFunction,
        inheritance_distance: usize,
        ancestor_chain: Vec<AggregateIdentity>,
        override_relationship: SdkDeclarationRelationship,
    },
    EnumVariant {
        enumeration: SdkEnumIdentity,
        raw_name: String,
        value: i64,
    },
    SearchResult {
        target: BrowserIdentity,
        package: String,
        owner: Option<AggregateIdentity>,
        declaration_kind: DeclarationKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserRow {
    pub identity: BrowserIdentity,
    pub depth: u16,
    pub label: String,
    pub kind: BrowserRowKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BrowserWork {
    pub descendants_visited: usize,
    pub relationships_scanned: usize,
    pub row_identities_projected: usize,
    pub search_candidates_examined: usize,
    pub rows_formatted: usize,
    pub maximum_returned_range: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserView {
    pub total_rows: usize,
    pub selected_rank: Option<usize>,
    pub rows: Vec<BrowserRow>,
    pub work: BrowserWork,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserActivation {
    None,
    Toggled(BrowserIdentity),
    Revealed(BrowserIdentity),
    EnumNavigated {
        from: BrowserIdentity,
        target: SdkEnumIdentity,
    },
    RelationshipNavigated {
        from: BrowserIdentity,
        target: AggregateIdentity,
        kind: SdkDeclarationRelationshipKind,
    },
    Unavailable(String),
}

pub struct SdkDeclarationBrowser {
    _snapshot: Arc<SdkSnapshot>,
    _presentation: Arc<CanonicalDisplayProjection>,
    roots: Vec<PackagePathNode>,
    package_paths: BTreeMap<String, Vec<String>>,
    package_declarations: BTreeMap<String, Vec<PackageDeclaration>>,
    aggregate_locations: BTreeMap<AggregateIdentity, AggregateLocation>,
    enum_locations: BTreeMap<SdkEnumIdentity, usize>,
    enum_references: BTreeMap<SdkPropertyIdentity, SdkEnumReference>,
    relationships: BTreeMap<(SdkDeclarationIdentity, SdkDeclarationRelationshipKind), Vec<usize>>,
    declaration_orders: BTreeMap<(AggregateIdentity, BrowserSort), Vec<DirectDeclaration>>,
    expanded_paths: BTreeSet<Vec<String>>,
    expanded_declarations: BTreeSet<BrowserIdentity>,
    collapsed_sections: BTreeSet<(AggregateIdentity, AggregateIdentity)>,
    kind_scope: KindScope,
    relevant_paths: BTreeSet<Vec<String>>,
    search_documents: Vec<SearchDocument>,
    search_query: String,
    search_results: Vec<usize>,
    search_candidates_examined: usize,
    selected: Option<BrowserIdentity>,
    sort: BrowserSort,
    navigation_history: Vec<BrowserIdentity>,
}

#[derive(Debug, Default)]
struct PackagePathNode {
    segment: String,
    path: Vec<String>,
    raw_packages: Vec<String>,
    children: Vec<PackagePathNode>,
}

#[derive(Debug, Default)]
struct PackagePathBuilder {
    raw_packages: Vec<String>,
    children: BTreeMap<String, PackagePathBuilder>,
}

#[derive(Debug)]
enum PackageDeclaration {
    Aggregate {
        identity: AggregateIdentity,
        display_name: String,
    },
    Enum {
        identity: SdkEnumIdentity,
        display_name: String,
    },
}

#[derive(Debug, Clone, Copy)]
struct AggregateLocation {
    kind: AggregateKind,
    index: usize,
}

#[derive(Debug)]
struct SearchDocument {
    target: BrowserIdentity,
    declaration_kind: DeclarationKind,
    owner_kind: Option<AggregateKind>,
    package: String,
    owner: Option<AggregateIdentity>,
    raw_name: String,
    display_name: String,
    normalized_package: String,
    normalized_owner: String,
    normalized_raw_name: String,
    normalized_cpp_type: String,
    normalized_target: String,
    searchable: String,
    result_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirectDeclaration {
    Property(usize),
    Function(usize),
}

impl SdkDeclarationBrowser {
    pub fn new(snapshot: Arc<SdkSnapshot>, presentation: Arc<CanonicalDisplayProjection>) -> Self {
        let (roots, package_paths) = build_package_paths(snapshot.packages.keys());
        let package_declarations = build_package_declarations(&snapshot, &presentation);
        let aggregate_locations = build_aggregate_locations(&snapshot);
        let enum_locations = build_enum_locations(&snapshot);
        let enum_references = snapshot
            .enum_references_for_navigation()
            .into_iter()
            .map(|reference| (reference.source.clone(), reference))
            .collect();
        let relationships = build_relationship_index(&snapshot);
        let declaration_orders = build_declaration_orders(&snapshot, &presentation);
        let search_documents = build_search_documents(&snapshot, &presentation, &relationships);
        let mut browser = Self {
            _snapshot: snapshot,
            _presentation: presentation,
            roots,
            package_paths,
            package_declarations,
            aggregate_locations,
            enum_locations,
            enum_references,
            relationships,
            declaration_orders,
            expanded_paths: BTreeSet::new(),
            expanded_declarations: BTreeSet::new(),
            collapsed_sections: BTreeSet::new(),
            kind_scope: KindScope::all(),
            relevant_paths: BTreeSet::new(),
            search_documents,
            search_query: String::new(),
            search_results: Vec::new(),
            search_candidates_examined: 0,
            selected: None,
            sort: BrowserSort::Declaration,
            navigation_history: Vec::new(),
        };
        browser.rebuild_relevant_paths();
        browser
    }

    pub fn kind_scope(&self) -> &KindScope {
        &self.kind_scope
    }

    pub fn owns_snapshot(&self, snapshot: &Arc<SdkSnapshot>) -> bool {
        Arc::ptr_eq(&self._snapshot, snapshot)
    }

    pub fn set_kind_scope(&mut self, scope: KindScope) {
        self.kind_scope = scope;
        self.rebuild_relevant_paths();
        if !self.search_query.is_empty() {
            self.rebuild_search_results();
        }
        self.restore_visible_selection();
    }

    #[cfg(test)]
    pub fn search(&self) -> &str {
        &self.search_query
    }

    pub fn set_search(&mut self, query: String) {
        self.search_query = query;
        self.rebuild_search_results();
        self.restore_visible_selection();
    }

    pub fn set_sort(&mut self, sort: BrowserSort) {
        self.sort = sort;
        self.restore_visible_selection();
    }

    pub fn selected_identity(&self) -> Option<&BrowserIdentity> {
        self.selected.as_ref()
    }

    pub fn is_expanded(&self, identity: &BrowserIdentity) -> bool {
        match identity {
            BrowserIdentity::PackagePath(path) => self.expanded_paths.contains(path),
            BrowserIdentity::ExactPackage(package) => self
                .package_paths
                .get(package)
                .is_some_and(|path| self.expanded_paths.contains(path)),
            BrowserIdentity::Aggregate(_) | BrowserIdentity::Enum(_) => {
                self.expanded_declarations.contains(identity)
            }
            BrowserIdentity::DeclarationSection { browsed, owner } => !self
                .collapsed_sections
                .contains(&(browsed.clone(), owner.clone())),
            BrowserIdentity::Metaclass(_)
            | BrowserIdentity::Relationship { .. }
            | BrowserIdentity::Property { .. }
            | BrowserIdentity::Function { .. }
            | BrowserIdentity::EnumVariant { .. } => false,
        }
    }

    pub fn selected_row(&self) -> Option<BrowserRow> {
        let rank = self.selected_rank()?;
        if !self.search_query.trim().is_empty() {
            return self.search_view(rank, 1).rows.into_iter().next();
        }
        let mut skip = rank;
        let mut rows = Vec::with_capacity(1);
        let mut work = BrowserWork::default();
        self.project_path_nodes(&self.roots, 0, &mut skip, 1, &mut rows, &mut work);
        rows.into_iter().next()
    }

    pub fn selected_rank(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        if !self.search_query.trim().is_empty() {
            return self.search_results.iter().position(|document_id| {
                self.search_documents
                    .get(*document_id)
                    .is_some_and(|document| &document.target == selected)
            });
        }
        self.tree_rank_of(selected)
    }

    pub fn select(&mut self, identity: &BrowserIdentity) -> bool {
        let visible = if self.search_query.trim().is_empty() {
            self.tree_rank_of(identity).is_some()
        } else {
            self.search_results.iter().any(|document_id| {
                self.search_documents
                    .get(*document_id)
                    .is_some_and(|document| &document.target == identity)
            })
        };
        if visible {
            self.selected = Some(identity.clone());
        }
        visible
    }

    pub fn select_rank(&mut self, rank: usize) -> bool {
        let identity = if self.search_query.trim().is_empty() {
            self.identity_at_tree_rank(rank)
        } else {
            self.search_results
                .get(rank)
                .and_then(|document_id| self.search_documents.get(*document_id))
                .map(|document| document.target.clone())
        };
        let Some(identity) = identity else {
            return false;
        };
        self.selected = Some(identity);
        true
    }

    pub fn reveal_identity(&mut self, identity: &BrowserIdentity) {
        self.reveal(identity);
    }

    pub fn activate_selected(&mut self) -> BrowserActivation {
        let Some(selected) = self.selected.clone() else {
            return BrowserActivation::None;
        };
        if !self.search_query.trim().is_empty() {
            self.search_query.clear();
            self.search_results.clear();
            self.reveal(&selected);
            return BrowserActivation::Revealed(selected);
        }
        if let Some(BrowserRow {
            kind:
                BrowserRowKind::Property {
                    enum_reference: Some(reference),
                    ..
                },
            ..
        }) = self.selected_row()
        {
            match reference.outcome {
                SdkEnumReferenceOutcome::Resolved { target } => {
                    self.navigation_history.push(selected.clone());
                    self.reveal(&BrowserIdentity::Enum(target.clone()));
                    return BrowserActivation::EnumNavigated {
                        from: selected,
                        target,
                    };
                }
                SdkEnumReferenceOutcome::Missing { diagnostic }
                | SdkEnumReferenceOutcome::Ambiguous { diagnostic, .. } => {
                    return BrowserActivation::Unavailable(diagnostic);
                }
            }
        }
        if let Some(BrowserRow {
            kind: BrowserRowKind::Relationship { relationship },
            ..
        }) = self.selected_row()
        {
            if let Some(SdkDeclarationIdentity::Aggregate(target)) =
                relationship.outcome.resolved_target()
            {
                let target = target.clone();
                self.navigation_history.push(selected.clone());
                self.reveal(&BrowserIdentity::Aggregate(target.clone()));
                return BrowserActivation::RelationshipNavigated {
                    from: selected,
                    target,
                    kind: relationship.kind,
                };
            }
            return BrowserActivation::Unavailable(
                relationship
                    .outcome
                    .diagnostic()
                    .unwrap_or("relationship has no resolved exact aggregate target")
                    .to_owned(),
            );
        }
        match selected {
            BrowserIdentity::PackagePath(_)
            | BrowserIdentity::ExactPackage(_)
            | BrowserIdentity::Aggregate(_)
            | BrowserIdentity::Enum(_) => {
                self.toggle(&selected);
                BrowserActivation::Toggled(selected)
            }
            BrowserIdentity::DeclarationSection { browsed, owner } => {
                let key = (browsed.clone(), owner.clone());
                if !self.collapsed_sections.remove(&key) {
                    self.collapsed_sections.insert(key);
                }
                self.restore_visible_selection();
                BrowserActivation::Toggled(BrowserIdentity::DeclarationSection { browsed, owner })
            }
            BrowserIdentity::Metaclass(_)
            | BrowserIdentity::Relationship { .. }
            | BrowserIdentity::Property { .. }
            | BrowserIdentity::Function { .. }
            | BrowserIdentity::EnumVariant { .. } => BrowserActivation::None,
        }
    }

    pub fn back_navigation(&mut self) -> Option<BrowserIdentity> {
        let identity = self.navigation_history.pop()?;
        self.reveal(&identity);
        Some(identity)
    }

    pub fn toggle(&mut self, identity: &BrowserIdentity) {
        let path = match identity {
            BrowserIdentity::PackagePath(path) => Some(path.clone()),
            BrowserIdentity::ExactPackage(raw_package) => {
                self.package_paths.get(raw_package).cloned()
            }
            BrowserIdentity::Aggregate(_) | BrowserIdentity::Enum(_) => {
                if !self.expanded_declarations.remove(identity) {
                    self.expanded_declarations.insert(identity.clone());
                }
                self.restore_visible_selection();
                return;
            }
            BrowserIdentity::Metaclass(_)
            | BrowserIdentity::Relationship { .. }
            | BrowserIdentity::DeclarationSection { .. }
            | BrowserIdentity::Property { .. }
            | BrowserIdentity::Function { .. }
            | BrowserIdentity::EnumVariant { .. } => None,
        };
        let Some(path) = path else {
            return;
        };
        if !self.expanded_paths.remove(&path) {
            self.expanded_paths.insert(path);
        }
        self.restore_visible_selection();
    }

    pub fn view(&self, start: usize, capacity: usize) -> BrowserView {
        if !self.search_query.trim().is_empty() {
            return self.search_view(start, capacity);
        }
        let returned = capacity.saturating_add(VIEW_OVERSCAN);
        let total_rows = self
            .roots
            .iter()
            .map(|node| self.visible_path_subtree_count(node))
            .sum();
        let mut rows = Vec::with_capacity(returned.min(total_rows));
        let mut skip = start;
        let mut work = BrowserWork::default();
        self.project_path_nodes(&self.roots, 0, &mut skip, returned, &mut rows, &mut work);
        work.row_identities_projected = rows.len();
        work.rows_formatted = rows.len();
        work.maximum_returned_range = rows.len();
        BrowserView {
            total_rows,
            selected_rank: self.selected_rank().or((total_rows != 0).then_some(0)),
            rows,
            work,
        }
    }

    fn search_view(&self, start: usize, capacity: usize) -> BrowserView {
        let limit = capacity.saturating_add(VIEW_OVERSCAN);
        let rows = self
            .search_results
            .iter()
            .skip(start)
            .take(limit)
            .filter_map(|document_id| self.search_documents.get(*document_id))
            .map(|document| BrowserRow {
                identity: document.target.clone(),
                depth: 0,
                label: document.result_label.clone(),
                kind: BrowserRowKind::SearchResult {
                    target: document.target.clone(),
                    package: document.package.clone(),
                    owner: document.owner.clone(),
                    declaration_kind: document.declaration_kind,
                },
            })
            .collect::<Vec<_>>();
        BrowserView {
            total_rows: self.search_results.len(),
            selected_rank: self
                .selected_rank()
                .or((!self.search_results.is_empty()).then_some(0)),
            work: BrowserWork {
                search_candidates_examined: self.search_candidates_examined,
                row_identities_projected: rows.len(),
                rows_formatted: rows.len(),
                maximum_returned_range: rows.len(),
                ..BrowserWork::default()
            },
            rows,
        }
    }

    fn rebuild_search_results(&mut self) {
        self.search_results.clear();
        self.search_candidates_examined = 0;
        let query = ParsedSearch::parse(&self.search_query);
        if query.is_empty() {
            return;
        }
        for (index, document) in self.search_documents.iter().enumerate() {
            self.search_candidates_examined += 1;
            if self.search_document_in_scope(document) && query.matches(document) {
                self.search_results.push(index);
            }
        }
    }

    fn reveal(&mut self, identity: &BrowserIdentity) {
        if let Some(path) = self.path_for_identity(identity) {
            for length in 1..=path.len() {
                self.expanded_paths.insert(path[..length].to_vec());
            }
        }
        match identity {
            BrowserIdentity::Property { browsed, owner, .. }
            | BrowserIdentity::Function {
                browsed,
                identity: SdkFunctionIdentity { owner, .. },
                ..
            } => {
                self.expanded_declarations
                    .insert(BrowserIdentity::Aggregate(browsed.clone()));
                self.collapsed_sections
                    .remove(&(browsed.clone(), owner.clone()));
            }
            BrowserIdentity::DeclarationSection { browsed, .. } => {
                self.expanded_declarations
                    .insert(BrowserIdentity::Aggregate(browsed.clone()));
            }
            BrowserIdentity::Metaclass(owner) | BrowserIdentity::Aggregate(owner) => {
                self.expanded_declarations
                    .insert(BrowserIdentity::Aggregate(owner.clone()));
            }
            BrowserIdentity::EnumVariant { enumeration, .. }
            | BrowserIdentity::Enum(enumeration) => {
                self.expanded_declarations
                    .insert(BrowserIdentity::Enum(enumeration.clone()));
            }
            BrowserIdentity::Relationship { source, .. } => match source {
                SdkDeclarationIdentity::Aggregate(owner) => {
                    self.expanded_declarations
                        .insert(BrowserIdentity::Aggregate(owner.clone()));
                }
                SdkDeclarationIdentity::Function(function) => {
                    self.expanded_declarations
                        .insert(BrowserIdentity::Aggregate(function.owner.clone()));
                }
            },
            BrowserIdentity::PackagePath(_) | BrowserIdentity::ExactPackage(_) => {}
        }
        self.selected = Some(identity.clone());
        self.restore_visible_selection();
    }

    fn restore_visible_selection(&mut self) {
        let mut candidate = self.selected.clone();
        while let Some(identity) = candidate.clone() {
            let visible = if self.search_query.trim().is_empty() {
                self.tree_rank_of(&identity).is_some()
            } else {
                self.search_results.iter().any(|document_id| {
                    self.search_documents
                        .get(*document_id)
                        .is_some_and(|document| document.target == identity)
                })
            };
            if visible {
                self.selected = Some(identity);
                return;
            }
            candidate = self.context_parent(&identity);
        }
        self.selected = if self.search_query.trim().is_empty() {
            self.identity_at_tree_rank(0)
        } else {
            self.search_results
                .first()
                .and_then(|document_id| self.search_documents.get(*document_id))
                .map(|document| document.target.clone())
        };
    }

    fn context_parent(&self, identity: &BrowserIdentity) -> Option<BrowserIdentity> {
        match identity {
            BrowserIdentity::Property { browsed, .. }
            | BrowserIdentity::Function { browsed, .. }
            | BrowserIdentity::DeclarationSection { browsed, .. }
            | BrowserIdentity::Metaclass(browsed) => {
                Some(BrowserIdentity::Aggregate(browsed.clone()))
            }
            BrowserIdentity::Relationship { source, .. } => match source {
                SdkDeclarationIdentity::Aggregate(owner) => {
                    Some(BrowserIdentity::Aggregate(owner.clone()))
                }
                SdkDeclarationIdentity::Function(function) => {
                    Some(BrowserIdentity::Aggregate(function.owner.clone()))
                }
            },
            BrowserIdentity::EnumVariant { enumeration, .. } => {
                Some(BrowserIdentity::Enum(enumeration.clone()))
            }
            BrowserIdentity::Aggregate(identity) => {
                Some(BrowserIdentity::ExactPackage(identity.package.clone()))
            }
            BrowserIdentity::Enum(identity) => {
                Some(BrowserIdentity::ExactPackage(identity.package.clone()))
            }
            BrowserIdentity::ExactPackage(raw_package) => self
                .package_paths
                .get(raw_package)
                .cloned()
                .map(BrowserIdentity::PackagePath),
            BrowserIdentity::PackagePath(path) if path.len() > 1 => Some(
                BrowserIdentity::PackagePath(path[..path.len() - 1].to_vec()),
            ),
            BrowserIdentity::PackagePath(_) => None,
        }
    }

    fn path_for_identity(&self, identity: &BrowserIdentity) -> Option<Vec<String>> {
        let package = match identity {
            BrowserIdentity::PackagePath(path) => return Some(path.clone()),
            BrowserIdentity::ExactPackage(package) => package,
            BrowserIdentity::Aggregate(identity) | BrowserIdentity::Metaclass(identity) => {
                &identity.package
            }
            BrowserIdentity::Enum(identity)
            | BrowserIdentity::EnumVariant {
                enumeration: identity,
                ..
            } => &identity.package,
            BrowserIdentity::Property { browsed, .. }
            | BrowserIdentity::Function { browsed, .. }
            | BrowserIdentity::DeclarationSection { browsed, .. } => &browsed.package,
            BrowserIdentity::Relationship { source, .. } => match source {
                SdkDeclarationIdentity::Aggregate(identity) => &identity.package,
                SdkDeclarationIdentity::Function(identity) => &identity.owner.package,
            },
        };
        self.package_paths.get(package).cloned()
    }

    fn tree_rank_of(&self, identity: &BrowserIdentity) -> Option<usize> {
        let target_path = self.path_for_identity(identity)?;
        let mut rank = 0;
        self.rank_in_path_nodes(&self.roots, &target_path, identity, &mut rank)
    }

    fn rank_in_path_nodes(
        &self,
        nodes: &[PackagePathNode],
        target_path: &[String],
        target: &BrowserIdentity,
        rank: &mut usize,
    ) -> Option<usize> {
        for node in nodes {
            let subtree_count = self.visible_path_subtree_count(node);
            if subtree_count == 0 {
                continue;
            }
            if !target_path.starts_with(&node.path) {
                *rank += subtree_count;
                continue;
            }
            if format_path_row(node, 0).identity == *target {
                return Some(*rank);
            }
            *rank += 1;
            if !self.expanded_paths.contains(&node.path) {
                return None;
            }
            if let Some(found) = self.rank_in_path_nodes(&node.children, target_path, target, rank)
            {
                return Some(found);
            }
            for raw_package in &node.raw_packages {
                let Some(declarations) = self.package_declarations.get(raw_package) else {
                    continue;
                };
                for declaration in declarations {
                    let count = self.visible_declaration_subtree_count(declaration);
                    if count == 0 {
                        continue;
                    }
                    if self.declaration_contains(declaration, target) {
                        return self.rank_in_declaration(declaration, target, rank);
                    }
                    *rank += count;
                }
            }
        }
        None
    }

    fn declaration_contains(
        &self,
        declaration: &PackageDeclaration,
        target: &BrowserIdentity,
    ) -> bool {
        match declaration {
            PackageDeclaration::Aggregate { identity, .. } => match target {
                BrowserIdentity::Aggregate(target) | BrowserIdentity::Metaclass(target) => {
                    target == identity
                }
                BrowserIdentity::Relationship { source, .. } => match source {
                    SdkDeclarationIdentity::Aggregate(target) => target == identity,
                    SdkDeclarationIdentity::Function(function) => &function.owner == identity,
                },
                BrowserIdentity::DeclarationSection { browsed, .. }
                | BrowserIdentity::Property { browsed, .. }
                | BrowserIdentity::Function { browsed, .. } => browsed == identity,
                BrowserIdentity::PackagePath(_)
                | BrowserIdentity::ExactPackage(_)
                | BrowserIdentity::Enum(_)
                | BrowserIdentity::EnumVariant { .. } => false,
            },
            PackageDeclaration::Enum { identity, .. } => match target {
                BrowserIdentity::Enum(target) => target == identity,
                BrowserIdentity::EnumVariant { enumeration, .. } => enumeration == identity,
                _ => false,
            },
        }
    }

    fn rank_in_declaration(
        &self,
        declaration: &PackageDeclaration,
        target: &BrowserIdentity,
        rank: &mut usize,
    ) -> Option<usize> {
        let root_identity = match declaration {
            PackageDeclaration::Aggregate { identity, .. } => {
                BrowserIdentity::Aggregate(identity.clone())
            }
            PackageDeclaration::Enum { identity, .. } => BrowserIdentity::Enum(identity.clone()),
        };
        if root_identity == *target {
            return Some(*rank);
        }
        *rank += 1;
        match declaration {
            PackageDeclaration::Aggregate { identity, .. }
                if self
                    .expanded_declarations
                    .contains(&BrowserIdentity::Aggregate(identity.clone())) =>
            {
                let metaclass = BrowserIdentity::Metaclass(identity.clone());
                if metaclass == *target {
                    return Some(*rank);
                }
                *rank += 1;
                let source = SdkDeclarationIdentity::Aggregate(identity.clone());
                for kind in [
                    SdkDeclarationRelationshipKind::Extends,
                    SdkDeclarationRelationshipKind::Implements,
                ] {
                    if let Some(ids) = self.relationships.get(&(source.clone(), kind)) {
                        for ordinal in 0..ids.len() {
                            let relationship = BrowserIdentity::Relationship {
                                source: source.clone(),
                                kind,
                                ordinal,
                            };
                            if relationship == *target {
                                return Some(*rank);
                            }
                            *rank += 1;
                        }
                    }
                }
                for (owner, _, _) in self.declaration_sections(identity) {
                    let Some(section) = self.aggregate_at(&owner) else {
                        continue;
                    };
                    let show_section = self.owner_kind_selected(identity.owner_kind)
                        || self.show_properties_for(identity) && !section.properties.is_empty()
                        || self.show_functions_for(identity) && !section.functions.is_empty();
                    if !show_section {
                        continue;
                    }
                    let section_identity = BrowserIdentity::DeclarationSection {
                        browsed: identity.clone(),
                        owner: owner.clone(),
                    };
                    if section_identity == *target {
                        return Some(*rank);
                    }
                    *rank += 1;
                    if self
                        .collapsed_sections
                        .contains(&(identity.clone(), owner.clone()))
                    {
                        continue;
                    }
                    if let Some(order) = self.declaration_orders.get(&(owner.clone(), self.sort)) {
                        for declaration in order {
                            let declaration_identity = match declaration {
                                DirectDeclaration::Property(index)
                                    if self.show_properties_for(identity) =>
                                {
                                    let property = &section.properties[*index];
                                    Some(BrowserIdentity::Property {
                                        browsed: identity.clone(),
                                        owner: owner.clone(),
                                        name: property.name.clone(),
                                        offset: property.offset,
                                        declaration_index: u32::try_from(*index)
                                            .unwrap_or(u32::MAX),
                                    })
                                }
                                DirectDeclaration::Function(index)
                                    if self.show_functions_for(identity) =>
                                {
                                    Some(BrowserIdentity::Function {
                                        browsed: identity.clone(),
                                        identity: SdkFunctionIdentity {
                                            owner: owner.clone(),
                                            name: section.functions[*index].name.clone(),
                                        },
                                        declaration_index: u32::try_from(*index)
                                            .unwrap_or(u32::MAX),
                                    })
                                }
                                DirectDeclaration::Property(_) | DirectDeclaration::Function(_) => {
                                    None
                                }
                            };
                            let Some(declaration_identity) = declaration_identity else {
                                continue;
                            };
                            if declaration_identity == *target {
                                return Some(*rank);
                            }
                            *rank += 1;
                        }
                    }
                }
            }
            PackageDeclaration::Enum { identity, .. }
                if self
                    .expanded_declarations
                    .contains(&BrowserIdentity::Enum(identity.clone())) =>
            {
                if let Some(enumeration) = self.enum_at(identity) {
                    for (declaration_index, (name, value)) in
                        enumeration.variants.iter().enumerate()
                    {
                        let variant = BrowserIdentity::EnumVariant {
                            enumeration: identity.clone(),
                            name: name.clone(),
                            value: *value,
                            declaration_index: u32::try_from(declaration_index).unwrap_or(u32::MAX),
                        };
                        if variant == *target {
                            return Some(*rank);
                        }
                        *rank += 1;
                    }
                }
            }
            PackageDeclaration::Aggregate { .. } | PackageDeclaration::Enum { .. } => {}
        }
        None
    }

    fn identity_at_tree_rank(&self, rank: usize) -> Option<BrowserIdentity> {
        let mut skip = rank;
        let mut rows = Vec::with_capacity(1);
        let mut work = BrowserWork::default();
        self.project_path_nodes(&self.roots, 0, &mut skip, 1, &mut rows, &mut work);
        rows.into_iter().next().map(|row| row.identity)
    }

    fn search_document_in_scope(&self, document: &SearchDocument) -> bool {
        match document.declaration_kind {
            DeclarationKind::Class => self.kind_scope.contains(DeclarationKind::Class),
            DeclarationKind::Struct => self.kind_scope.contains(DeclarationKind::Struct),
            DeclarationKind::Enum => self.kind_scope.contains(DeclarationKind::Enum),
            DeclarationKind::Property => {
                self.kind_scope.contains(DeclarationKind::Property)
                    || document
                        .owner_kind
                        .is_some_and(|kind| self.owner_kind_selected(kind))
            }
            DeclarationKind::Function => {
                self.kind_scope.contains(DeclarationKind::Function)
                    || document
                        .owner_kind
                        .is_some_and(|kind| self.owner_kind_selected(kind))
            }
        }
    }

    fn visible_path_subtree_count(&self, node: &PackagePathNode) -> usize {
        if !self.path_is_relevant(node) {
            return 0;
        }
        let expanded = self.expanded_paths.contains(&node.path);
        let structural = if expanded {
            node.children
                .iter()
                .map(|child| self.visible_path_subtree_count(child))
                .sum::<usize>()
        } else {
            0
        };
        let declarations = if expanded {
            node.raw_packages
                .iter()
                .map(|raw| {
                    self.package_declarations
                        .get(raw)
                        .map_or(0, |declarations| {
                            declarations
                                .iter()
                                .map(|declaration| {
                                    self.visible_declaration_subtree_count(declaration)
                                })
                                .sum()
                        })
                })
                .sum::<usize>()
        } else {
            0
        };
        1 + structural + declarations
    }

    fn project_path_nodes(
        &self,
        nodes: &[PackagePathNode],
        depth: u16,
        skip: &mut usize,
        limit: usize,
        rows: &mut Vec<BrowserRow>,
        work: &mut BrowserWork,
    ) {
        for node in nodes {
            if rows.len() == limit {
                return;
            }
            let subtree_count = self.visible_path_subtree_count(node);
            if subtree_count == 0 {
                continue;
            }
            if *skip >= subtree_count {
                *skip -= subtree_count;
                continue;
            }
            if *skip == 0 {
                rows.push(format_path_row(node, depth));
                if depth > 0 {
                    work.descendants_visited += 1;
                }
            } else {
                *skip -= 1;
            }
            if self.expanded_paths.contains(&node.path) {
                self.project_path_nodes(&node.children, depth + 1, skip, limit, rows, work);
                for raw_package in &node.raw_packages {
                    self.project_package_declarations(
                        raw_package,
                        depth + 1,
                        skip,
                        limit,
                        rows,
                        work,
                    );
                }
            }
        }
    }

    fn project_package_declarations(
        &self,
        raw_package: &str,
        depth: u16,
        skip: &mut usize,
        limit: usize,
        rows: &mut Vec<BrowserRow>,
        work: &mut BrowserWork,
    ) {
        let Some(declarations) = self.package_declarations.get(raw_package) else {
            return;
        };
        for declaration in declarations {
            if rows.len() == limit {
                return;
            }
            let subtree_count = self.visible_declaration_subtree_count(declaration);
            if subtree_count == 0 {
                continue;
            }
            if *skip >= subtree_count {
                *skip -= subtree_count;
                continue;
            }
            if *skip == 0 {
                rows.push(match declaration {
                    PackageDeclaration::Aggregate {
                        identity,
                        display_name,
                    } => BrowserRow {
                        identity: BrowserIdentity::Aggregate(identity.clone()),
                        depth,
                        label: display_name.clone(),
                        kind: BrowserRowKind::Aggregate {
                            identity: identity.clone(),
                        },
                    },
                    PackageDeclaration::Enum {
                        identity,
                        display_name,
                    } => BrowserRow {
                        identity: BrowserIdentity::Enum(identity.clone()),
                        depth,
                        label: display_name.clone(),
                        kind: BrowserRowKind::Enum {
                            identity: identity.clone(),
                        },
                    },
                });
                work.descendants_visited += 1;
            } else {
                *skip -= 1;
            }
            match declaration {
                PackageDeclaration::Aggregate { identity, .. }
                    if self
                        .expanded_declarations
                        .contains(&BrowserIdentity::Aggregate(identity.clone())) =>
                {
                    self.project_aggregate(identity, depth + 1, skip, limit, rows, work);
                }
                PackageDeclaration::Enum { identity, .. }
                    if self
                        .expanded_declarations
                        .contains(&BrowserIdentity::Enum(identity.clone())) =>
                {
                    self.project_enum(identity, depth + 1, skip, limit, rows, work);
                }
                PackageDeclaration::Enum { .. } | PackageDeclaration::Aggregate { .. } => {}
            }
        }
    }

    fn visible_declaration_subtree_count(&self, declaration: &PackageDeclaration) -> usize {
        match declaration {
            PackageDeclaration::Aggregate { identity, .. }
                if !self.aggregate_is_relevant(identity) =>
            {
                0
            }
            PackageDeclaration::Aggregate { identity, .. }
                if self
                    .expanded_declarations
                    .contains(&BrowserIdentity::Aggregate(identity.clone())) =>
            {
                1 + self.aggregate_children_count(identity)
            }
            PackageDeclaration::Enum { identity, .. }
                if !self.kind_scope.contains(DeclarationKind::Enum) =>
            {
                let _ = identity;
                0
            }
            PackageDeclaration::Enum { identity, .. }
                if self
                    .expanded_declarations
                    .contains(&BrowserIdentity::Enum(identity.clone())) =>
            {
                1 + self
                    .enum_at(identity)
                    .map_or(0, |enumeration| enumeration.variants.len())
            }
            PackageDeclaration::Aggregate { .. } | PackageDeclaration::Enum { .. } => 1,
        }
    }

    fn project_enum(
        &self,
        identity: &SdkEnumIdentity,
        depth: u16,
        skip: &mut usize,
        limit: usize,
        rows: &mut Vec<BrowserRow>,
        work: &mut BrowserWork,
    ) {
        let Some(enumeration) = self.enum_at(identity) else {
            return;
        };
        for (declaration_index, (raw_name, value)) in enumeration.variants.iter().enumerate() {
            if rows.len() >= limit {
                return;
            }
            if *skip != 0 {
                *skip -= 1;
                continue;
            }
            let display_name = self
                ._presentation
                .display(&CanonicalIdentity::EnumVariant {
                    package: identity.package.clone(),
                    enum_raw_name: identity.name.clone(),
                    raw_name: raw_name.clone(),
                    value: *value,
                })
                .unwrap_or(raw_name)
                .to_owned();
            self.push_projected_row(
                BrowserRow {
                    identity: BrowserIdentity::EnumVariant {
                        enumeration: identity.clone(),
                        name: raw_name.clone(),
                        value: *value,
                        declaration_index: u32::try_from(declaration_index).unwrap_or(u32::MAX),
                    },
                    depth,
                    label: format!("{display_name} = {value}"),
                    kind: BrowserRowKind::EnumVariant {
                        enumeration: identity.clone(),
                        raw_name: raw_name.clone(),
                        value: *value,
                    },
                },
                skip,
                limit,
                rows,
                work,
            );
        }
    }

    fn aggregate_children_count(&self, identity: &AggregateIdentity) -> usize {
        let source = SdkDeclarationIdentity::Aggregate(identity.clone());
        let relationship_count = [
            SdkDeclarationRelationshipKind::Extends,
            SdkDeclarationRelationshipKind::Implements,
        ]
        .into_iter()
        .map(|kind| {
            self.relationships
                .get(&(source.clone(), kind))
                .map_or(0, Vec::len)
        })
        .sum::<usize>();
        let declaration_count = self
            .declaration_sections(identity)
            .into_iter()
            .map(|(owner, _, _)| {
                self.aggregate_at(&owner).map_or(0, |aggregate| {
                    let property_count = if self.show_properties_for(identity) {
                        aggregate.properties.len()
                    } else {
                        0
                    };
                    let function_count = if self.show_functions_for(identity) {
                        aggregate.functions.len()
                    } else {
                        0
                    };
                    usize::from(
                        self.owner_kind_selected(identity.owner_kind)
                            || property_count != 0
                            || function_count != 0,
                    ) + if self
                        .collapsed_sections
                        .contains(&(identity.clone(), owner.clone()))
                    {
                        0
                    } else {
                        property_count + function_count
                    }
                })
            })
            .sum::<usize>();
        1 + relationship_count + declaration_count
    }

    fn project_aggregate(
        &self,
        identity: &AggregateIdentity,
        depth: u16,
        skip: &mut usize,
        limit: usize,
        rows: &mut Vec<BrowserRow>,
        work: &mut BrowserWork,
    ) {
        let Some(aggregate) = self.aggregate_at(identity) else {
            return;
        };
        if *skip != 0 {
            *skip -= 1;
        } else if rows.len() < limit {
            rows.push(BrowserRow {
                identity: BrowserIdentity::Metaclass(identity.clone()),
                depth,
                label: format!("metaclass {}", aggregate.metaclass),
                kind: BrowserRowKind::Metaclass {
                    owner: identity.clone(),
                    name: aggregate.metaclass.clone(),
                },
            });
            work.descendants_visited += 1;
        }
        let source = SdkDeclarationIdentity::Aggregate(identity.clone());
        for kind in [
            SdkDeclarationRelationshipKind::Extends,
            SdkDeclarationRelationshipKind::Implements,
        ] {
            if let Some(relationship_ids) = self.relationships.get(&(source.clone(), kind)) {
                for (ordinal, relationship_id) in relationship_ids.iter().copied().enumerate() {
                    if rows.len() >= limit {
                        return;
                    }
                    if *skip != 0 {
                        *skip -= 1;
                        continue;
                    }
                    let relationship =
                        self._snapshot.declaration_relationships[relationship_id].clone();
                    self.push_projected_row(
                        BrowserRow {
                            identity: BrowserIdentity::Relationship {
                                source: source.clone(),
                                kind,
                                ordinal,
                            },
                            depth,
                            label: format!(
                                "{} {}",
                                relationship.kind,
                                relationship.outcome.status_name()
                            ),
                            kind: BrowserRowKind::Relationship { relationship },
                        },
                        skip,
                        limit,
                        rows,
                        work,
                    );
                }
            }
        }
        for (owner, inheritance_distance, ancestor_chain) in self.declaration_sections(identity) {
            let Some(section_aggregate) = self.aggregate_at(&owner) else {
                continue;
            };
            let section_visible = self.owner_kind_selected(identity.owner_kind)
                || self.show_properties_for(identity) && !section_aggregate.properties.is_empty()
                || self.show_functions_for(identity) && !section_aggregate.functions.is_empty();
            if !section_visible {
                continue;
            }
            let collapsed = self
                .collapsed_sections
                .contains(&(identity.clone(), owner.clone()));
            let direct_count = if collapsed {
                0
            } else {
                self.visible_direct_declaration_count(identity, section_aggregate)
            };
            if *skip > direct_count {
                *skip -= 1 + direct_count;
                continue;
            }
            if rows.len() >= limit {
                return;
            }
            if *skip != 0 {
                *skip -= 1;
            } else {
                rows.push(BrowserRow {
                    identity: BrowserIdentity::DeclarationSection {
                        browsed: identity.clone(),
                        owner: owner.clone(),
                    },
                    depth,
                    label: if inheritance_distance == 0 {
                        "Declared here".into()
                    } else {
                        format!("Inherited from {owner}")
                    },
                    kind: BrowserRowKind::DeclarationSection {
                        browsed: identity.clone(),
                        owner: owner.clone(),
                        inheritance_distance,
                        ancestor_chain: ancestor_chain.clone(),
                    },
                });
                work.descendants_visited += 1;
            }
            if collapsed {
                continue;
            }
            self.project_direct_declarations(
                &owner,
                inheritance_distance,
                &ancestor_chain,
                depth + 1,
                skip,
                limit,
                rows,
                work,
            );
        }
    }

    fn visible_direct_declaration_count(
        &self,
        browsed: &AggregateIdentity,
        aggregate: &crate::sdk_snapshot::SdkAggregate,
    ) -> usize {
        let properties = if self.show_properties_for(browsed) {
            aggregate.properties.len()
        } else {
            0
        };
        let functions = if self.show_functions_for(browsed) {
            aggregate.functions.len()
        } else {
            0
        };
        properties + functions
    }

    #[allow(clippy::too_many_arguments)]
    fn project_direct_declarations(
        &self,
        owner: &AggregateIdentity,
        inheritance_distance: usize,
        ancestor_chain: &[AggregateIdentity],
        depth: u16,
        skip: &mut usize,
        limit: usize,
        rows: &mut Vec<BrowserRow>,
        work: &mut BrowserWork,
    ) {
        let Some(aggregate) = self.aggregate_at(owner) else {
            return;
        };
        let Some(order) = self.declaration_orders.get(&(owner.clone(), self.sort)) else {
            return;
        };
        let browsed = ancestor_chain.first().unwrap_or(owner);
        for declaration in order {
            if rows.len() >= limit {
                return;
            }
            let visible = match declaration {
                DirectDeclaration::Property(_) => self.show_properties_for(browsed),
                DirectDeclaration::Function(_) => self.show_functions_for(browsed),
            };
            if !visible {
                continue;
            }
            if *skip != 0 {
                *skip -= 1;
                continue;
            }
            if let Some(row) = self.direct_declaration_row(
                aggregate,
                *declaration,
                browsed,
                owner,
                inheritance_distance,
                ancestor_chain,
                depth,
            ) {
                self.push_projected_row(row, skip, limit, rows, work);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn direct_declaration_row(
        &self,
        aggregate: &crate::sdk_snapshot::SdkAggregate,
        declaration: DirectDeclaration,
        browsed: &AggregateIdentity,
        owner: &AggregateIdentity,
        inheritance_distance: usize,
        ancestor_chain: &[AggregateIdentity],
        depth: u16,
    ) -> Option<BrowserRow> {
        match declaration {
            DirectDeclaration::Property(index) => {
                let property = aggregate.properties.get(index)?;
                let target_suffix = property
                    .normalized_type
                    .target
                    .as_ref()
                    .map(|target| format!(" -> {target}"))
                    .unwrap_or_default();
                let display_name = self
                    ._presentation
                    .display(&CanonicalIdentity::Property {
                        owner: owner.clone(),
                        raw_name: property.name.clone(),
                        offset: property.offset,
                    })
                    .unwrap_or(&property.name)
                    .to_owned();
                Some(BrowserRow {
                    identity: BrowserIdentity::Property {
                        browsed: browsed.clone(),
                        owner: owner.clone(),
                        name: property.name.clone(),
                        offset: property.offset,
                        declaration_index: u32::try_from(index).unwrap_or(u32::MAX),
                    },
                    depth,
                    label: format!(
                        "{display_name} @ 0x{:X}: {}{target_suffix}",
                        property.offset, property.cpp_type,
                    ),
                    kind: BrowserRowKind::Property {
                        selector: SdkSelector {
                            package: owner.package.clone(),
                            owner_kind: owner.owner_kind,
                            owner: owner.owner.clone(),
                            property: property.name.clone(),
                        },
                        owner: owner.clone(),
                        name: property.name.clone(),
                        display_name,
                        cpp_type: property.cpp_type.clone(),
                        offset: property.offset,
                        declaration_index: u32::try_from(index).unwrap_or(u32::MAX),
                        size: property.size,
                        boundary: property.normalized_type.boundary,
                        target: property.normalized_type.target.clone(),
                        enum_reference: self
                            .enum_references
                            .get(&SdkPropertyIdentity {
                                owner: owner.clone(),
                                name: property.name.clone(),
                                offset: property.offset,
                                declaration_index: u32::try_from(index).unwrap_or(u32::MAX),
                            })
                            .cloned(),
                        inheritance_distance,
                        ancestor_chain: ancestor_chain.to_vec(),
                    },
                })
            }
            DirectDeclaration::Function(index) => {
                let function = aggregate.functions.get(index)?;
                let function_identity = SdkFunctionIdentity {
                    owner: owner.clone(),
                    name: function.name.clone(),
                };
                let source = SdkDeclarationIdentity::Function(function_identity.clone());
                let override_relationship = self
                    .relationships
                    .get(&(source.clone(), SdkDeclarationRelationshipKind::Overrides))
                    .and_then(|ids| ids.first())
                    .map(|id| self._snapshot.declaration_relationships[*id].clone())
                    .unwrap_or_else(|| {
                        SdkDeclarationRelationship::missing(
                            SdkDeclarationRelationshipKind::Overrides,
                            source,
                            "SDK index has no exact function override evidence",
                        )
                    });
                let display_name = self
                    ._presentation
                    .display(&CanonicalIdentity::Function {
                        identity: function_identity.clone(),
                    })
                    .unwrap_or(&function.name)
                    .to_owned();
                Some(BrowserRow {
                    identity: BrowserIdentity::Function {
                        browsed: browsed.clone(),
                        identity: function_identity.clone(),
                        declaration_index: u32::try_from(index).unwrap_or(u32::MAX),
                    },
                    depth,
                    label: format!("fn {display_name} flags 0x{:X}", function.flags),
                    kind: BrowserRowKind::Function {
                        identity: function_identity,
                        display_name,
                        function: function.clone(),
                        inheritance_distance,
                        ancestor_chain: ancestor_chain.to_vec(),
                        override_relationship,
                    },
                })
            }
        }
    }

    fn push_projected_row(
        &self,
        row: BrowserRow,
        skip: &mut usize,
        limit: usize,
        rows: &mut Vec<BrowserRow>,
        work: &mut BrowserWork,
    ) {
        if *skip != 0 {
            *skip -= 1;
        } else if rows.len() < limit {
            rows.push(row);
            work.descendants_visited += 1;
        }
    }

    fn aggregate_at(
        &self,
        identity: &AggregateIdentity,
    ) -> Option<&crate::sdk_snapshot::SdkAggregate> {
        let location = self.aggregate_locations.get(identity)?;
        let package = self._snapshot.packages.get(&identity.package)?;
        match location.kind {
            AggregateKind::Class => package.classes.get(location.index),
            AggregateKind::Struct => package.structs.get(location.index),
        }
    }

    fn enum_at(&self, identity: &SdkEnumIdentity) -> Option<&crate::sdk_snapshot::SdkEnum> {
        let index = *self.enum_locations.get(identity)?;
        self._snapshot
            .packages
            .get(&identity.package)?
            .enums
            .get(index)
    }

    fn declaration_sections(
        &self,
        identity: &AggregateIdentity,
    ) -> Vec<(AggregateIdentity, usize, Vec<AggregateIdentity>)> {
        let mut sections = Vec::new();
        let mut current = identity.clone();
        let mut chain = Vec::new();
        let mut seen = BTreeSet::new();
        while seen.insert(current.clone()) && self.aggregate_locations.contains_key(&current) {
            chain.push(current.clone());
            sections.push((current.clone(), chain.len() - 1, chain.clone()));
            let source = SdkDeclarationIdentity::Aggregate(current.clone());
            let Some(next) = self
                .relationships
                .get(&(source, SdkDeclarationRelationshipKind::Extends))
                .and_then(|ids| ids.first())
                .and_then(|id| {
                    self._snapshot.declaration_relationships[*id]
                        .outcome
                        .resolved_target()
                })
                .and_then(|target| match target {
                    SdkDeclarationIdentity::Aggregate(target) => Some(target.clone()),
                    SdkDeclarationIdentity::Function(_) => None,
                })
            else {
                break;
            };
            current = next;
        }
        sections
    }

    fn path_is_relevant(&self, node: &PackagePathNode) -> bool {
        self.relevant_paths.contains(&node.path)
    }

    fn rebuild_relevant_paths(&mut self) {
        self.relevant_paths.clear();
        for (raw_package, path) in &self.package_paths {
            let relevant = self
                .package_declarations
                .get(raw_package)
                .is_some_and(|declarations| {
                    declarations.iter().any(|declaration| match declaration {
                        PackageDeclaration::Aggregate { identity, .. } => {
                            self.aggregate_is_relevant(identity)
                        }
                        PackageDeclaration::Enum { .. } => {
                            self.kind_scope.contains(DeclarationKind::Enum)
                        }
                    })
                });
            if relevant || self.kind_scope.is_all() {
                for length in 1..=path.len() {
                    self.relevant_paths.insert(path[..length].to_vec());
                }
            }
        }
    }

    fn aggregate_is_relevant(&self, identity: &AggregateIdentity) -> bool {
        if self.owner_kind_selected(identity.owner_kind) {
            return true;
        }
        self.declaration_sections(identity)
            .into_iter()
            .filter_map(|(owner, _, _)| self.aggregate_at(&owner))
            .any(|aggregate| {
                self.kind_scope.contains(DeclarationKind::Property)
                    && !aggregate.properties.is_empty()
                    || self.kind_scope.contains(DeclarationKind::Function)
                        && !aggregate.functions.is_empty()
            })
    }

    fn owner_kind_selected(&self, kind: AggregateKind) -> bool {
        self.kind_scope.contains(match kind {
            AggregateKind::Class => DeclarationKind::Class,
            AggregateKind::Struct => DeclarationKind::Struct,
        })
    }

    fn show_properties_for(&self, browsed: &AggregateIdentity) -> bool {
        self.owner_kind_selected(browsed.owner_kind)
            || self.kind_scope.contains(DeclarationKind::Property)
    }

    fn show_functions_for(&self, browsed: &AggregateIdentity) -> bool {
        self.owner_kind_selected(browsed.owner_kind)
            || self.kind_scope.contains(DeclarationKind::Function)
    }
}

#[derive(Debug, Default)]
struct ParsedSearch {
    package: Vec<String>,
    owner: Vec<String>,
    property: Vec<String>,
    cpp_type: Vec<String>,
    target: Vec<String>,
    kinds: Vec<DeclarationKind>,
    residual: Vec<String>,
    impossible: bool,
}

impl ParsedSearch {
    fn parse(input: &str) -> Self {
        let mut parsed = Self::default();
        for token in input.split_whitespace().map(str::to_ascii_lowercase) {
            if let Some(value) = token.strip_prefix("package:") {
                if value.is_empty() {
                    parsed.impossible = true;
                } else {
                    parsed.package.push(value.to_owned());
                }
            } else if let Some(value) = token.strip_prefix("owner:") {
                if value.is_empty() {
                    parsed.impossible = true;
                } else {
                    parsed.owner.push(value.to_owned());
                }
            } else if let Some(value) = token.strip_prefix("property:") {
                if value.is_empty() {
                    parsed.impossible = true;
                } else {
                    parsed.property.push(value.to_owned());
                }
            } else if let Some(value) = token.strip_prefix("type:") {
                if value.is_empty() {
                    parsed.impossible = true;
                } else {
                    parsed.cpp_type.push(value.to_owned());
                }
            } else if let Some(value) = token.strip_prefix("target:") {
                if value.is_empty() {
                    parsed.impossible = true;
                } else {
                    parsed.target.push(value.to_owned());
                }
            } else if let Some(value) = token.strip_prefix("kind:") {
                match value {
                    "class" => parsed.kinds.push(DeclarationKind::Class),
                    "struct" => parsed.kinds.push(DeclarationKind::Struct),
                    "enum" => parsed.kinds.push(DeclarationKind::Enum),
                    "property" => parsed.kinds.push(DeclarationKind::Property),
                    "function" => parsed.kinds.push(DeclarationKind::Function),
                    _ => parsed.impossible = true,
                }
            } else {
                parsed.residual.push(token);
            }
        }
        parsed
    }

    fn is_empty(&self) -> bool {
        !self.impossible
            && self.package.is_empty()
            && self.owner.is_empty()
            && self.property.is_empty()
            && self.cpp_type.is_empty()
            && self.target.is_empty()
            && self.kinds.is_empty()
            && self.residual.is_empty()
    }

    fn matches(&self, document: &SearchDocument) -> bool {
        !self.impossible
            && self
                .package
                .iter()
                .all(|term| document.normalized_package.contains(term))
            && self
                .owner
                .iter()
                .all(|term| document.normalized_owner.contains(term))
            && self.property.iter().all(|term| {
                document.declaration_kind == DeclarationKind::Property
                    && document.normalized_raw_name.contains(term)
            })
            && self
                .cpp_type
                .iter()
                .all(|term| document.normalized_cpp_type.contains(term))
            && self
                .target
                .iter()
                .all(|term| document.normalized_target.contains(term))
            && self
                .kinds
                .iter()
                .all(|kind| document.declaration_kind == *kind)
            && self
                .residual
                .iter()
                .all(|term| document.searchable.contains(term))
    }
}

fn build_search_documents(
    snapshot: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
    relationships: &BTreeMap<(SdkDeclarationIdentity, SdkDeclarationRelationshipKind), Vec<usize>>,
) -> Vec<SearchDocument> {
    let mut documents = Vec::new();
    for (package_name, package) in &snapshot.packages {
        for aggregate in package.classes.iter().chain(package.structs.iter()) {
            let owner = aggregate.identity();
            let declaration_kind = match aggregate.kind {
                AggregateKind::Class => DeclarationKind::Class,
                AggregateKind::Struct => DeclarationKind::Struct,
            };
            let display_name = presentation
                .display(&CanonicalIdentity::Aggregate {
                    identity: owner.clone(),
                })
                .unwrap_or(&aggregate.cpp_name)
                .to_owned();
            let relationship_text = [
                SdkDeclarationRelationshipKind::Extends,
                SdkDeclarationRelationshipKind::Implements,
            ]
            .into_iter()
            .filter_map(|kind| {
                relationships.get(&(SdkDeclarationIdentity::Aggregate(owner.clone()), kind))
            })
            .flatten()
            .map(|id| {
                let relationship = &snapshot.declaration_relationships[*id];
                let target = relationship
                    .outcome
                    .resolved_target()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                let diagnostic = relationship.outcome.diagnostic().unwrap_or_default();
                format!(
                    "relationship:{} {} status:{} target:{target} {target} diagnostic:{diagnostic}",
                    relationship.kind,
                    relationship.kind,
                    relationship.outcome.status_name()
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
            documents.push(SearchDocument {
                target: BrowserIdentity::Aggregate(owner.clone()),
                declaration_kind,
                owner_kind: Some(aggregate.kind),
                package: package_name.clone(),
                owner: Some(owner.clone()),
                raw_name: aggregate.name.clone(),
                display_name: display_name.clone(),
                normalized_package: package_name.to_ascii_lowercase(),
                normalized_owner: aggregate.name.to_ascii_lowercase(),
                normalized_raw_name: aggregate.name.to_ascii_lowercase(),
                normalized_cpp_type: aggregate.cpp_name.to_ascii_lowercase(),
                normalized_target: String::new(),
                searchable: format!(
                    "package:{package_name} {package_name} owner:{} {} {} kind:{} metaclass:{} {relationship_text}",
                    aggregate.name,
                    aggregate.name,
                    display_name,
                    match declaration_kind {
                        DeclarationKind::Class => "class",
                        DeclarationKind::Struct => "struct",
                        _ => unreachable!(),
                    },
                    aggregate.metaclass,
                )
                .to_ascii_lowercase(),
                result_label: format!("{declaration_kind:?} {package_name}::{display_name}"),
            });
            for (declaration_index, property) in aggregate.properties.iter().enumerate() {
                let property_display = presentation
                    .display(&CanonicalIdentity::Property {
                        owner: owner.clone(),
                        raw_name: property.name.clone(),
                        offset: property.offset,
                    })
                    .unwrap_or(&property.name)
                    .to_owned();
                let target_text = property
                    .normalized_type
                    .target
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                let target_suffix = if target_text.is_empty() {
                    String::new()
                } else {
                    format!(" -> {target_text}")
                };
                documents.push(SearchDocument {
                    target: BrowserIdentity::Property {
                        browsed: owner.clone(),
                        owner: owner.clone(),
                        name: property.name.clone(),
                        offset: property.offset,
                        declaration_index: u32::try_from(declaration_index).unwrap_or(u32::MAX),
                    },
                    declaration_kind: DeclarationKind::Property,
                    owner_kind: Some(aggregate.kind),
                    package: package_name.clone(),
                    owner: Some(owner.clone()),
                    raw_name: property.name.clone(),
                    display_name: property_display.clone(),
                    normalized_package: package_name.to_ascii_lowercase(),
                    normalized_owner: aggregate.name.to_ascii_lowercase(),
                    normalized_raw_name: property.name.to_ascii_lowercase(),
                    normalized_cpp_type: property.cpp_type.to_ascii_lowercase(),
                    normalized_target: property
                        .normalized_type
                        .target
                        .as_ref()
                        .map(|target| format!("{target} {}", target.owner).to_ascii_lowercase())
                        .unwrap_or_default(),
                    searchable: format!(
                        "package:{package_name} {package_name} owner:{} {} property:{} {} raw:{} canonical:{} type:{} target:{target_text} {target_text} 0x{:X} offset:0x{:X} property_bits:0x{:X}",
                        aggregate.name,
                        aggregate.name,
                        property.name,
                        property.name,
                        property.name,
                        property_display,
                        property.cpp_type,
                        property.offset,
                        property.offset,
                        property.flags,
                    )
                    .to_ascii_lowercase(),
                    result_label: format!(
                        "property {package_name}::{}::{property_display} @ 0x{:X}: {}{target_suffix}",
                        aggregate.name, property.offset, property.cpp_type,
                    ),
                });
            }
            for (declaration_index, function) in aggregate.functions.iter().enumerate() {
                let identity = SdkFunctionIdentity {
                    owner: owner.clone(),
                    name: function.name.clone(),
                };
                let display_name = presentation
                    .display(&CanonicalIdentity::Function {
                        identity: identity.clone(),
                    })
                    .unwrap_or(&function.name)
                    .to_owned();
                let override_text = relationships
                    .get(&(
                        SdkDeclarationIdentity::Function(identity.clone()),
                        SdkDeclarationRelationshipKind::Overrides,
                    ))
                    .into_iter()
                    .flatten()
                    .map(|id| {
                        let relationship = &snapshot.declaration_relationships[*id];
                        let target = relationship
                            .outcome
                            .resolved_target()
                            .map(ToString::to_string)
                            .unwrap_or_default();
                        let diagnostic = relationship.outcome.diagnostic().unwrap_or_default();
                        format!(
                            "relationship:{} {} status:{} target:{target} {target} diagnostic:{diagnostic}",
                            relationship.kind,
                            relationship.kind,
                            relationship.outcome.status_name(),
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                documents.push(SearchDocument {
                    target: BrowserIdentity::Function {
                        browsed: owner.clone(),
                        identity,
                        declaration_index: u32::try_from(declaration_index)
                            .unwrap_or(u32::MAX),
                    },
                    declaration_kind: DeclarationKind::Function,
                    owner_kind: Some(aggregate.kind),
                    package: package_name.clone(),
                    owner: Some(owner.clone()),
                    raw_name: function.name.clone(),
                    display_name: display_name.clone(),
                    normalized_package: package_name.to_ascii_lowercase(),
                    normalized_owner: aggregate.name.to_ascii_lowercase(),
                    normalized_raw_name: function.name.to_ascii_lowercase(),
                    normalized_cpp_type: "function".into(),
                    normalized_target: String::new(),
                    searchable: format!(
                        "package:{package_name} {package_name} owner:{} {} function:{} {} canonical:{} kind:function flags:0x{:X} {override_text}",
                        aggregate.name,
                        aggregate.name,
                        function.name,
                        function.name,
                        display_name,
                        function.flags,
                    )
                    .to_ascii_lowercase(),
                    result_label: format!(
                        "function {package_name}::{}::{display_name} flags 0x{:X}",
                        aggregate.name, function.flags
                    ),
                });
            }
        }
        for enumeration in &package.enums {
            let identity = SdkEnumIdentity {
                package: package_name.clone(),
                name: enumeration.name.clone(),
            };
            let display_name = presentation
                .display(&CanonicalIdentity::Enum {
                    package: package_name.clone(),
                    raw_name: enumeration.name.clone(),
                })
                .unwrap_or(&enumeration.cpp_name)
                .to_owned();
            documents.push(SearchDocument {
                target: BrowserIdentity::Enum(identity.clone()),
                declaration_kind: DeclarationKind::Enum,
                owner_kind: None,
                package: package_name.clone(),
                owner: None,
                raw_name: enumeration.name.clone(),
                display_name: display_name.clone(),
                normalized_package: package_name.to_ascii_lowercase(),
                normalized_owner: String::new(),
                normalized_raw_name: enumeration.name.to_ascii_lowercase(),
                normalized_cpp_type: enumeration.cpp_name.to_ascii_lowercase(),
                normalized_target: String::new(),
                searchable: format!(
                    "package:{package_name} {package_name} enum:{} {} canonical:{} kind:enum type:{}",
                    enumeration.name, enumeration.name, display_name, enumeration.cpp_name
                )
                .to_ascii_lowercase(),
                result_label: format!("enum {package_name}::{display_name}"),
            });
            for (declaration_index, (raw_name, value)) in enumeration.variants.iter().enumerate() {
                let variant_display = presentation
                    .display(&CanonicalIdentity::EnumVariant {
                        package: package_name.clone(),
                        enum_raw_name: enumeration.name.clone(),
                        raw_name: raw_name.clone(),
                        value: *value,
                    })
                    .unwrap_or(raw_name)
                    .to_owned();
                documents.push(SearchDocument {
                    target: BrowserIdentity::EnumVariant {
                        enumeration: identity.clone(),
                        name: raw_name.clone(),
                        value: *value,
                        declaration_index: u32::try_from(declaration_index)
                            .unwrap_or(u32::MAX),
                    },
                    declaration_kind: DeclarationKind::Enum,
                    owner_kind: None,
                    package: package_name.clone(),
                    owner: None,
                    raw_name: raw_name.clone(),
                    display_name: variant_display.clone(),
                    normalized_package: package_name.to_ascii_lowercase(),
                    normalized_owner: String::new(),
                    normalized_raw_name: raw_name.to_ascii_lowercase(),
                    normalized_cpp_type: enumeration.cpp_name.to_ascii_lowercase(),
                    normalized_target: String::new(),
                    searchable: format!(
                        "package:{package_name} {package_name} enum:{} variant:{} {} canonical:{} kind:enum type:{} value:{}",
                        enumeration.name,
                        raw_name,
                        raw_name,
                        variant_display,
                        enumeration.cpp_name,
                        value,
                    )
                    .to_ascii_lowercase(),
                    result_label: format!(
                        "enum variant {package_name}::{}::{variant_display} = {value}",
                        enumeration.name
                    ),
                });
            }
        }
    }
    documents.sort_by(|left, right| {
        (
            &left.package,
            left.owner.as_ref().map(|owner| &owner.owner),
            left.declaration_kind,
            &left.raw_name,
            &left.display_name,
        )
            .cmp(&(
                &right.package,
                right.owner.as_ref().map(|owner| &owner.owner),
                right.declaration_kind,
                &right.raw_name,
                &right.display_name,
            ))
    });
    documents
}

fn build_aggregate_locations(
    snapshot: &SdkSnapshot,
) -> BTreeMap<AggregateIdentity, AggregateLocation> {
    let mut locations = BTreeMap::new();
    for package in snapshot.packages.values() {
        for (index, aggregate) in package.classes.iter().enumerate() {
            locations.insert(
                aggregate.identity(),
                AggregateLocation {
                    kind: AggregateKind::Class,
                    index,
                },
            );
        }
        for (index, aggregate) in package.structs.iter().enumerate() {
            locations.insert(
                aggregate.identity(),
                AggregateLocation {
                    kind: AggregateKind::Struct,
                    index,
                },
            );
        }
    }
    locations
}

fn build_enum_locations(snapshot: &SdkSnapshot) -> BTreeMap<SdkEnumIdentity, usize> {
    let mut locations = BTreeMap::new();
    for package in snapshot.packages.values() {
        for (index, enumeration) in package.enums.iter().enumerate() {
            locations.insert(
                SdkEnumIdentity {
                    package: enumeration.package.clone(),
                    name: enumeration.name.clone(),
                },
                index,
            );
        }
    }
    locations
}

fn build_relationship_index(
    snapshot: &SdkSnapshot,
) -> BTreeMap<(SdkDeclarationIdentity, SdkDeclarationRelationshipKind), Vec<usize>> {
    let mut relationships = BTreeMap::new();
    for (index, relationship) in snapshot.declaration_relationships.iter().enumerate() {
        relationships
            .entry((relationship.source.clone(), relationship.kind))
            .or_insert_with(Vec::new)
            .push(index);
    }
    relationships
}

fn build_declaration_orders(
    snapshot: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
) -> BTreeMap<(AggregateIdentity, BrowserSort), Vec<DirectDeclaration>> {
    let mut orders = BTreeMap::new();
    for aggregate in snapshot.aggregates() {
        let owner = aggregate.identity();
        let declaration_order = aggregate
            .properties
            .iter()
            .enumerate()
            .map(|(index, _)| DirectDeclaration::Property(index))
            .chain(
                aggregate
                    .functions
                    .iter()
                    .enumerate()
                    .map(|(index, _)| DirectDeclaration::Function(index)),
            )
            .collect::<Vec<_>>();
        for sort in [
            BrowserSort::Declaration,
            BrowserSort::Name,
            BrowserSort::Offset,
            BrowserSort::Type,
        ] {
            let mut order = declaration_order.clone();
            if sort != BrowserSort::Declaration {
                order.sort_by(|left, right| {
                    declaration_sort_key(aggregate, &owner, presentation, *left, sort).cmp(
                        &declaration_sort_key(aggregate, &owner, presentation, *right, sort),
                    )
                });
            }
            orders.insert((owner.clone(), sort), order);
        }
    }
    orders
}

fn declaration_sort_key(
    aggregate: &crate::sdk_snapshot::SdkAggregate,
    owner: &AggregateIdentity,
    presentation: &CanonicalDisplayProjection,
    declaration: DirectDeclaration,
    sort: BrowserSort,
) -> (String, String, u32, String, usize) {
    match declaration {
        DirectDeclaration::Property(index) => {
            let property = &aggregate.properties[index];
            let display = presentation
                .display(&CanonicalIdentity::Property {
                    owner: owner.clone(),
                    raw_name: property.name.clone(),
                    offset: property.offset,
                })
                .unwrap_or(&property.name);
            let primary = match sort {
                BrowserSort::Name => display.to_ascii_lowercase(),
                BrowserSort::Offset => format!("{:08X}", property.offset),
                BrowserSort::Type => property.cpp_type.to_ascii_lowercase(),
                BrowserSort::Declaration => String::new(),
            };
            (
                primary,
                display.to_owned(),
                property.offset,
                property.name.clone(),
                index,
            )
        }
        DirectDeclaration::Function(index) => {
            let identity = SdkFunctionIdentity {
                owner: owner.clone(),
                name: aggregate.functions[index].name.clone(),
            };
            let display = presentation
                .display(&CanonicalIdentity::Function { identity })
                .unwrap_or(&aggregate.functions[index].name);
            let primary = match sort {
                BrowserSort::Name => display.to_ascii_lowercase(),
                BrowserSort::Offset => "FFFFFFFF".into(),
                BrowserSort::Type => "function".into(),
                BrowserSort::Declaration => String::new(),
            };
            (
                primary,
                display.to_owned(),
                u32::MAX,
                aggregate.functions[index].name.clone(),
                index,
            )
        }
    }
}

fn build_package_declarations(
    snapshot: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
) -> BTreeMap<String, Vec<PackageDeclaration>> {
    let mut declarations = BTreeMap::<String, Vec<PackageDeclaration>>::new();
    for (raw_package, package) in &snapshot.packages {
        let package_declarations = declarations.entry(raw_package.clone()).or_default();
        for aggregate in package.classes.iter().chain(package.structs.iter()) {
            let identity = aggregate.identity();
            let display_name = presentation
                .display(&CanonicalIdentity::Aggregate {
                    identity: identity.clone(),
                })
                .unwrap_or(&aggregate.cpp_name)
                .to_owned();
            package_declarations.push(PackageDeclaration::Aggregate {
                identity,
                display_name,
            });
        }
        for enumeration in &package.enums {
            let identity = SdkEnumIdentity {
                package: enumeration.package.clone(),
                name: enumeration.name.clone(),
            };
            let display_name = presentation
                .display(&CanonicalIdentity::Enum {
                    package: identity.package.clone(),
                    raw_name: identity.name.clone(),
                })
                .unwrap_or(&enumeration.cpp_name)
                .to_owned();
            package_declarations.push(PackageDeclaration::Enum {
                identity,
                display_name,
            });
        }
        package_declarations.sort_by(|left, right| {
            let left_key = match left {
                PackageDeclaration::Aggregate {
                    identity,
                    display_name,
                } => (
                    0,
                    display_name.to_ascii_lowercase(),
                    display_name,
                    identity.to_string(),
                ),
                PackageDeclaration::Enum {
                    identity,
                    display_name,
                } => (
                    1,
                    display_name.to_ascii_lowercase(),
                    display_name,
                    identity.to_string(),
                ),
            };
            let right_key = match right {
                PackageDeclaration::Aggregate {
                    identity,
                    display_name,
                } => (
                    0,
                    display_name.to_ascii_lowercase(),
                    display_name,
                    identity.to_string(),
                ),
                PackageDeclaration::Enum {
                    identity,
                    display_name,
                } => (
                    1,
                    display_name.to_ascii_lowercase(),
                    display_name,
                    identity.to_string(),
                ),
            };
            left_key.cmp(&right_key)
        });
    }
    declarations
}

fn format_path_row(node: &PackagePathNode, depth: u16) -> BrowserRow {
    BrowserRow {
        identity: if node.raw_packages.len() == 1 {
            BrowserIdentity::ExactPackage(node.raw_packages[0].clone())
        } else {
            BrowserIdentity::PackagePath(node.path.clone())
        },
        depth,
        label: node.segment.clone(),
        kind: if node.raw_packages.len() == 1 {
            BrowserRowKind::ExactPackage {
                raw_package: node.raw_packages[0].clone(),
            }
        } else {
            BrowserRowKind::PackagePath {
                raw_packages: node.raw_packages.clone(),
            }
        },
    }
}

fn build_package_paths<'a>(
    packages: impl Iterator<Item = &'a String>,
) -> (Vec<PackagePathNode>, BTreeMap<String, Vec<String>>) {
    let mut roots = BTreeMap::<String, PackagePathBuilder>::new();
    let mut package_paths = BTreeMap::new();
    for raw_package in packages {
        let segments = package_path_segments(raw_package);
        insert_package_path(&mut roots, &segments, raw_package);
        package_paths.insert(raw_package.clone(), segments);
    }
    (finish_package_paths(roots, Vec::new()), package_paths)
}

fn insert_package_path(
    siblings: &mut BTreeMap<String, PackagePathBuilder>,
    segments: &[String],
    raw_package: &str,
) {
    let Some((segment, remaining)) = segments.split_first() else {
        return;
    };
    let node = siblings.entry(segment.clone()).or_default();
    if remaining.is_empty() {
        node.raw_packages.push(raw_package.to_owned());
    } else {
        insert_package_path(&mut node.children, remaining, raw_package);
    }
}

fn finish_package_paths(
    builders: BTreeMap<String, PackagePathBuilder>,
    parent: Vec<String>,
) -> Vec<PackagePathNode> {
    let mut nodes = builders
        .into_iter()
        .map(|(segment, mut builder)| {
            builder.raw_packages.sort();
            let mut path = parent.clone();
            path.push(segment.clone());
            PackagePathNode {
                segment,
                path: path.clone(),
                raw_packages: builder.raw_packages,
                children: finish_package_paths(builder.children, path),
            }
        })
        .collect::<Vec<_>>();
    nodes.sort_by(|left, right| {
        natural_case_insensitive_cmp(&left.segment, &right.segment)
            .then_with(|| left.segment.cmp(&right.segment))
            .then_with(|| left.raw_packages.cmp(&right.raw_packages))
            .then_with(|| left.path.cmp(&right.path))
    });
    nodes
}

fn natural_case_insensitive_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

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

fn package_path_segments(raw: &str) -> Vec<String> {
    if !raw.starts_with('/') {
        if valid_package_segment(raw) {
            return vec![raw.to_owned(), "Script".to_owned(), raw.to_owned()];
        }
        return vec!["Unparsed Packages".to_owned(), raw.to_owned()];
    }

    let parts = raw[1..].split('/').collect::<Vec<_>>();
    if parts.len() == 2 && parts[0] == "Script" && valid_package_segment(parts[1]) {
        return vec![
            parts[1].to_owned(),
            "Script".to_owned(),
            parts[1].to_owned(),
        ];
    }
    if parts.is_empty() || parts.iter().any(|part| !valid_package_segment(part)) {
        return vec!["Unparsed Packages".to_owned(), raw.to_owned()];
    }
    parts.into_iter().map(str::to_owned).collect()
}

fn valid_package_segment(segment: &str) -> bool {
    !segment.is_empty() && segment != "." && segment != ".."
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{
        AggregateKind, BoundaryKind, NormalizedType, SdkAggregate, SdkAuthorityModel, SdkEnum,
        SdkFunction, SdkPackage, SdkProperty,
    };
    use std::collections::BTreeMap;

    fn verified_packages(names: &[&str]) -> SdkSnapshot {
        let provenance = crate::sdk_snapshot::test_provenance("browser", 1, 0x2000_0000);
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
            authority_model: SdkAuthorityModel::CurrentInvocationSemantic,
            provenance,
            packages: names
                .iter()
                .map(|name| ((*name).to_owned(), SdkPackage::default()))
                .collect::<BTreeMap<_, _>>(),
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            bootstrap_discoveries,
            runtime_discoveries,
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();
        snapshot
    }

    fn declaration_fixture() -> SdkSnapshot {
        let mut snapshot = verified_packages(&["Engine"]);
        snapshot.packages.insert(
            "Engine".into(),
            SdkPackage {
                classes: vec![SdkAggregate {
                    kind: AggregateKind::Class,
                    metaclass: "Class".into(),
                    package: "Engine".into(),
                    name: "Actor".into(),
                    cpp_name: "AActor".into(),
                    super_cpp_name: None,
                    super_size: 0,
                    size: 0x100,
                    alignment: 8,
                    properties: vec![SdkProperty {
                        name: "Location".into(),
                        property_class: "StructProperty".into(),
                        cpp_type: "FVector".into(),
                        offset: 0x20,
                        element_size: 0xC,
                        array_dim: 1,
                        size: 0xC,
                        flags: 0,
                        bool_mask: None,
                        normalized_type: NormalizedType {
                            boundary: BoundaryKind::Scalar,
                            target: None,
                        },
                    }],
                    functions: vec![SdkFunction {
                        name: "Tick".into(),
                        flags: 0x400,
                        params: Vec::new(),
                    }],
                }],
                enums: vec![SdkEnum {
                    package: "Engine".into(),
                    name: "EMode".into(),
                    cpp_name: "EMode".into(),
                    variants: vec![("Idle".into(), 0), ("Running".into(), 1)],
                }],
                ..SdkPackage::default()
            },
        );
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();
        snapshot
    }

    #[test]
    fn collapsed_package_path_tree_projects_only_the_requested_root_range() {
        let snapshot = verified_packages(&[
            "/Game/Engine/Weapons/Rifle",
            "/Engine/EngineDamageTypes/DmgTypeBP_Environmental",
            "Engine",
        ]);
        let browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );

        let view = browser.view(0, 1);

        assert_eq!(view.total_rows, 2);
        assert_eq!(
            view.rows
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            ["Engine", "Game"]
        );
        assert_eq!(view.work.descendants_visited, 0);
        assert!(view.rows.len() <= 1 + VIEW_OVERSCAN);
    }

    #[test]
    fn package_paths_expand_without_losing_exact_raw_package_identity() {
        let snapshot = verified_packages(&[
            "/Game/Engine/Weapons/Rifle",
            "/Engine/EngineDamageTypes/DmgTypeBP_Environmental",
            "Engine",
            "/Game//Malformed",
        ]);
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );

        browser.toggle(&BrowserIdentity::PackagePath(vec!["Engine".into()]));
        browser.toggle(&BrowserIdentity::PackagePath(vec![
            "Engine".into(),
            "Script".into(),
        ]));

        let view = browser.view(0, 20);
        assert!(view.rows.iter().any(|row| {
            row.label == "Engine"
                && row.depth == 2
                && row.kind
                    == BrowserRowKind::ExactPackage {
                        raw_package: "Engine".into(),
                    }
        }));
        assert!(view.rows.iter().any(|row| {
            row.label == "Unparsed Packages"
                && row.identity == BrowserIdentity::PackagePath(vec!["Unparsed Packages".into()])
        }));
        assert_eq!(view.work.descendants_visited, 3);
    }

    #[test]
    fn package_path_rules_cover_script_native_parent_and_malformed_identities() {
        let raw_packages = [
            "/Game/Engine/Weapons/Rifle",
            "/Engine/EngineDamageTypes/DmgTypeBP_Environmental",
            "Engine",
            "CoreUObject",
            "/Script/P",
            "/Game/Parent",
            "/Game/Parent/Child",
            "/Game//Malformed",
        ];
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(verified_packages(&raw_packages)),
            Arc::new(CanonicalDisplayProjection::raw()),
        );

        for raw_package in raw_packages {
            let identity = BrowserIdentity::ExactPackage(raw_package.into());
            browser.reveal_identity(&identity);
            assert_eq!(browser.selected_identity(), Some(&identity));
            assert_eq!(browser.selected_row().unwrap().identity, identity);
        }

        browser.reveal_identity(&BrowserIdentity::ExactPackage("/Game/Parent".into()));
        let parent = browser.selected_row().unwrap();
        assert_eq!(parent.label, "Parent");
        assert!(matches!(
            parent.kind,
            BrowserRowKind::ExactPackage { ref raw_package }
                if raw_package == "/Game/Parent"
        ));
        assert!(browser.view(0, 100).rows.iter().any(|row| {
            row.label == "Child"
                && row.identity == BrowserIdentity::ExactPackage("/Game/Parent/Child".into())
        }));
    }

    #[test]
    fn package_path_siblings_use_case_insensitive_natural_order() {
        let browser = SdkDeclarationBrowser::new(
            Arc::new(verified_packages(&["Item10", "item2", "Item1"])),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        assert_eq!(
            browser
                .view(0, 20)
                .rows
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            ["Item1", "item2", "Item10"]
        );
    }

    #[test]
    fn coincident_native_and_script_packages_share_one_node_with_both_raw_identities() {
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(verified_packages(&["P", "/Script/P"])),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        browser.reveal_identity(&BrowserIdentity::ExactPackage("P".into()));
        let row = browser.selected_row().unwrap();
        assert_eq!(
            row.identity,
            BrowserIdentity::PackagePath(vec!["P".into(), "Script".into(), "P".into()])
        );
        assert!(matches!(
            row.kind,
            BrowserRowKind::PackagePath { ref raw_packages }
                if raw_packages == &["/Script/P", "P"]
        ));
        assert_eq!(
            browser
                .view(0, 20)
                .rows
                .iter()
                .filter(|row| row.depth == 2 && row.label == "P")
                .count(),
            1
        );
    }

    #[test]
    fn expanding_one_package_projects_declarations_without_their_descendants() {
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(declaration_fixture()),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        browser.toggle(&BrowserIdentity::PackagePath(vec!["Engine".into()]));
        browser.toggle(&BrowserIdentity::PackagePath(vec![
            "Engine".into(),
            "Script".into(),
        ]));
        browser.toggle(&BrowserIdentity::ExactPackage("Engine".into()));

        let view = browser.view(0, 20);

        assert!(
            view.rows
                .iter()
                .any(|row| matches!(row.kind, BrowserRowKind::Aggregate { .. }))
        );
        assert!(
            view.rows
                .iter()
                .any(|row| matches!(row.kind, BrowserRowKind::Enum { .. }))
        );
        assert!(!view.rows.iter().any(|row| matches!(
            row.kind,
            BrowserRowKind::Property { .. }
                | BrowserRowKind::Function { .. }
                | BrowserRowKind::EnumVariant { .. }
        )));
        assert_eq!(view.work.relationships_scanned, 0);
    }

    #[test]
    fn expanding_one_aggregate_projects_only_its_indexed_declaration_sections() {
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(declaration_fixture()),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        browser.toggle(&BrowserIdentity::PackagePath(vec!["Engine".into()]));
        browser.toggle(&BrowserIdentity::PackagePath(vec![
            "Engine".into(),
            "Script".into(),
        ]));
        browser.toggle(&BrowserIdentity::ExactPackage("Engine".into()));
        browser.toggle(&BrowserIdentity::Aggregate(AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        }));

        let view = browser.view(0, 40);

        assert!(
            view.rows
                .iter()
                .any(|row| matches!(row.kind, BrowserRowKind::Metaclass { .. }))
        );
        assert!(
            view.rows
                .iter()
                .any(|row| matches!(row.kind, BrowserRowKind::Relationship { .. }))
        );
        assert!(
            view.rows
                .iter()
                .any(|row| matches!(row.kind, BrowserRowKind::DeclarationSection { .. }))
        );
        assert!(view.rows.iter().any(|row| matches!(
            &row.kind,
            BrowserRowKind::Property { name, .. } if name == "Location"
        )));
        assert!(view.rows.iter().any(|row| matches!(
            &row.kind,
            BrowserRowKind::Function { identity, .. } if identity.name == "Tick"
        )));
        assert_eq!(view.work.relationships_scanned, 0);
    }

    #[test]
    fn declaration_sections_collapse_without_rebuilding_unrelated_rows() {
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(declaration_fixture()),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        let owner = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        };
        let property = BrowserIdentity::Property {
            browsed: owner.clone(),
            owner: owner.clone(),
            name: "Location".into(),
            offset: 0x20,
            declaration_index: 0,
        };
        browser.reveal_identity(&property);
        let before = browser.view(0, 40).total_rows;
        let section = BrowserIdentity::DeclarationSection {
            browsed: owner.clone(),
            owner,
        };
        browser.select(&section);
        assert!(matches!(
            browser.activate_selected(),
            BrowserActivation::Toggled(ref identity) if *identity == section
        ));
        let after = browser.view(0, 40);
        assert_eq!(before - after.total_rows, 2);
        assert_eq!(after.work.relationships_scanned, 0);
    }

    #[test]
    fn enums_expand_into_signed_browse_only_variants() {
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(declaration_fixture()),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        browser.toggle(&BrowserIdentity::PackagePath(vec!["Engine".into()]));
        browser.toggle(&BrowserIdentity::PackagePath(vec![
            "Engine".into(),
            "Script".into(),
        ]));
        browser.toggle(&BrowserIdentity::ExactPackage("Engine".into()));
        browser.toggle(&BrowserIdentity::Enum(SdkEnumIdentity {
            package: "Engine".into(),
            name: "EMode".into(),
        }));

        let view = browser.view(0, 40);
        let variants = view
            .rows
            .iter()
            .filter_map(|row| match &row.kind {
                BrowserRowKind::EnumVariant {
                    raw_name, value, ..
                } => Some((raw_name.as_str(), *value)),
                _ => None,
            })
            .collect::<Vec<_>>();

        assert_eq!(variants, [("Idle", 0), ("Running", 1)]);
    }

    #[test]
    fn declaration_kind_filter_uses_union_semantics_and_keeps_context_only_owners() {
        let mut snapshot = declaration_fixture();
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .structs
            .push(SdkAggregate {
                kind: AggregateKind::Struct,
                metaclass: "ScriptStruct".into(),
                package: "Engine".into(),
                name: "Vector".into(),
                cpp_name: "FVector".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0xC,
                alignment: 4,
                properties: Vec::new(),
                functions: Vec::new(),
            });
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        browser.set_kind_scope(KindScope::from_kinds([
            DeclarationKind::Struct,
            DeclarationKind::Enum,
        ]));
        browser.toggle(&BrowserIdentity::PackagePath(vec!["Engine".into()]));
        browser.toggle(&BrowserIdentity::PackagePath(vec![
            "Engine".into(),
            "Script".into(),
        ]));
        browser.toggle(&BrowserIdentity::ExactPackage("Engine".into()));

        let view = browser.view(0, 40);
        assert!(view.rows.iter().any(|row| row.label == "FVector"));
        assert!(view.rows.iter().any(|row| row.label == "EMode"));
        assert!(!view.rows.iter().any(|row| row.label == "AActor"));

        browser.set_kind_scope(KindScope::from_kinds([
            DeclarationKind::Property,
            DeclarationKind::Function,
        ]));
        let view = browser.view(0, 40);
        assert!(view.rows.iter().any(|row| row.label == "AActor"));
        assert!(!view.rows.iter().any(|row| row.label == "EMode"));
        assert!(!view.rows.iter().any(|row| row.label == "FVector"));
    }

    #[test]
    fn search_returns_each_exact_declaration_once_and_range_formats_only_the_viewport() {
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(declaration_fixture()),
            Arc::new(CanonicalDisplayProjection::raw()),
        );

        browser.set_search("flag".into());
        let view = browser.view(0, 1);

        assert_eq!(view.total_rows, 1);
        assert_eq!(view.rows.len(), 1);
        assert!(matches!(
            &view.rows[0].kind,
            BrowserRowKind::SearchResult {
                declaration_kind: DeclarationKind::Function,
                ..
            }
        ));
        assert!(view.rows[0].label.contains("Engine"));
        assert!(view.rows[0].label.contains("Actor"));
        assert!(view.rows[0].label.contains("Tick"));
        assert_eq!(view.work.descendants_visited, 0);
        assert!(view.work.rows_formatted <= 1 + VIEW_OVERSCAN);

        browser.set_search("package:engine owner:actor property:location type:fvector".into());
        let view = browser.view(0, 1);
        assert_eq!(view.total_rows, 1);
        assert!(matches!(
            &view.rows[0].kind,
            BrowserRowKind::SearchResult {
                declaration_kind: DeclarationKind::Property,
                ..
            }
        ));
    }

    #[test]
    fn inline_property_rows_and_search_results_show_and_search_the_exact_target() {
        let mut snapshot = declaration_fixture();
        let target = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Struct,
            owner: "Vector".into(),
        };
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        engine.classes[0].properties[0].normalized_type = NormalizedType {
            boundary: BoundaryKind::InlineStruct,
            target: Some(target.clone()),
        };
        engine.structs.push(SdkAggregate {
            kind: AggregateKind::Struct,
            metaclass: "ScriptStruct".into(),
            package: "Engine".into(),
            name: "Vector".into(),
            cpp_name: "FVector".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0xC,
            alignment: 4,
            properties: Vec::new(),
            functions: Vec::new(),
        });
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        let property = BrowserIdentity::Property {
            browsed: AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            },
            owner: AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            },
            name: "Location".into(),
            offset: 0x20,
            declaration_index: 0,
        };

        browser.reveal_identity(&property);
        assert_eq!(
            browser.selected_row().unwrap().label,
            "Location @ 0x20: FVector -> struct Engine::Vector"
        );

        browser.set_search("target:vector".into());
        let view = browser.view(0, 1);
        assert_eq!(view.total_rows, 1);
        assert_eq!(
            view.rows[0].label,
            "property Engine::Actor::Location @ 0x20: FVector -> struct Engine::Vector"
        );
    }

    #[test]
    fn broad_function_search_is_exact_cardinality_and_viewport_bounded() {
        let mut snapshot = declaration_fixture();
        let actor = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        actor.functions = (0..128)
            .map(|index| SdkFunction {
                name: format!("Flagged{index}"),
                flags: 0x400,
                params: Vec::new(),
            })
            .collect();
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );

        browser.set_search("flag".into());
        let view = browser.view(0, 1);
        assert_eq!(view.total_rows, 128);
        assert!(view.rows.len() <= 1 + VIEW_OVERSCAN);
        assert!(view.work.rows_formatted <= 1 + VIEW_OVERSCAN);
        assert_eq!(view.work.descendants_visited, 0);
        assert_eq!(view.work.relationships_scanned, 0);
        assert!(view.work.search_candidates_examined >= 128);
        assert_eq!(
            browser
                .search_results
                .iter()
                .filter_map(|id| browser.search_documents.get(*id))
                .map(|document| &document.target)
                .collect::<BTreeSet<_>>()
                .len(),
            128
        );

        browser.set_search(String::new());
        let owner = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        };
        let last = BrowserIdentity::Function {
            browsed: owner.clone(),
            identity: SdkFunctionIdentity {
                owner,
                name: "Flagged127".into(),
            },
            declaration_index: 127,
        };
        browser.reveal_identity(&last);
        let rank = browser.selected_rank().unwrap();
        let tree_view = browser.view(rank, 1);
        assert_eq!(tree_view.rows[0].identity, last);
        assert!(tree_view.work.descendants_visited <= 1 + VIEW_OVERSCAN);
        assert!(tree_view.work.rows_formatted <= 1 + VIEW_OVERSCAN);
    }

    #[test]
    #[ignore = "run as a release benchmark with --ignored --nocapture"]
    fn release_benchmark_large_fixture_reports_index_search_and_projection_work() {
        let mut snapshot = declaration_fixture();
        let actor = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        actor.functions = (0..25_000)
            .map(|index| SdkFunction {
                name: format!("FlaggedFunction{index}"),
                flags: 0x400,
                params: Vec::new(),
            })
            .collect();
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();

        let started = std::time::Instant::now();
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        let indexing = started.elapsed();
        browser.set_search("flag".into());
        let search = started.elapsed().saturating_sub(indexing);
        let view = browser.view(12_500, 40);
        let projection = started
            .elapsed()
            .saturating_sub(indexing)
            .saturating_sub(search);

        assert_eq!(view.total_rows, 25_000);
        assert!(view.rows.len() <= 40 + VIEW_OVERSCAN);
        assert!(view.work.rows_formatted <= 40 + VIEW_OVERSCAN);
        assert_eq!(view.work.descendants_visited, 0);
        eprintln!(
            "browser benchmark: declarations=25000 indexing={indexing:?} search={search:?} projection={projection:?} work={:?}",
            view.work
        );
    }

    #[test]
    fn search_reveal_and_projection_changes_preserve_stable_selection_identity() {
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(declaration_fixture()),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        let property = BrowserIdentity::Property {
            browsed: AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            },
            owner: AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            },
            name: "Location".into(),
            offset: 0x20,
            declaration_index: 0,
        };

        browser.set_search("property:location".into());
        browser.select(&property);
        assert_eq!(
            browser.activate_selected(),
            BrowserActivation::Revealed(property.clone())
        );
        assert_eq!(browser.search(), "");
        assert_eq!(browser.selected_identity(), Some(&property));

        browser.set_kind_scope(KindScope::from_kinds([DeclarationKind::Property]));
        assert_eq!(browser.selected_identity(), Some(&property));
        let rank = browser.selected_rank().unwrap();
        assert_eq!(browser.view(rank, 1).rows[0].identity, property);

        browser.toggle(&BrowserIdentity::Aggregate(AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        }));
        assert_eq!(
            browser.selected_identity(),
            Some(&BrowserIdentity::Aggregate(AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            }))
        );
    }

    #[test]
    fn browser_sort_reorders_only_declaration_siblings_and_preserves_selection() {
        let mut snapshot = declaration_fixture();
        let actor = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        let mut zeta = actor.properties[0].clone();
        zeta.name = "Zeta".into();
        zeta.offset = 0x10;
        let mut alpha = actor.properties[0].clone();
        alpha.name = "Alpha".into();
        alpha.offset = 0x30;
        actor.properties = vec![zeta, actor.properties[0].clone(), alpha];
        snapshot.verify().unwrap();
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        let location = BrowserIdentity::Property {
            browsed: AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            },
            owner: AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            },
            name: "Location".into(),
            offset: 0x20,
            declaration_index: 1,
        };
        browser.reveal(&location);
        browser.select(&location);

        browser.set_sort(BrowserSort::Offset);
        let offsets = browser
            .view(0, 40)
            .rows
            .iter()
            .filter_map(|row| match &row.kind {
                BrowserRowKind::Property { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(offsets, ["Zeta", "Location", "Alpha"]);

        browser.set_sort(BrowserSort::Name);
        let names = browser
            .view(0, 40)
            .rows
            .iter()
            .filter_map(|row| match &row.kind {
                BrowserRowKind::Property { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(names, ["Alpha", "Location", "Zeta"]);
        assert_eq!(browser.selected_identity(), Some(&location));
    }

    #[test]
    fn enum_reference_navigation_is_read_only_and_back_returns_to_exact_property() {
        let mut snapshot = declaration_fixture();
        let actor = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        let mut mode = actor.properties[0].clone();
        mode.name = "Mode".into();
        mode.property_class = "EnumProperty".into();
        mode.cpp_type = "EMode".into();
        mode.offset = 0x40;
        let mut modes = mode.clone();
        modes.name = "Modes".into();
        modes.property_class = "ArrayProperty".into();
        modes.cpp_type = "TArray<EMode>".into();
        modes.offset = 0x50;
        let mut mode_set = mode.clone();
        mode_set.name = "ModeSet".into();
        mode_set.property_class = "SetProperty".into();
        mode_set.cpp_type = "TSet<EMode>".into();
        mode_set.offset = 0x60;
        actor.properties.extend([mode, modes, mode_set]);
        snapshot.populate_test_enum_references();
        snapshot.verify().unwrap();
        let mut previous_schema = snapshot.clone();
        previous_schema.schema_version = 16;
        previous_schema.verify().unwrap();
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        let owner = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        };
        let target = SdkEnumIdentity {
            package: "Engine".into(),
            name: "EMode".into(),
        };

        for (declaration_index, name, offset) in
            [(1, "Mode", 0x40), (2, "Modes", 0x50), (3, "ModeSet", 0x60)]
        {
            let property = BrowserIdentity::Property {
                browsed: owner.clone(),
                owner: owner.clone(),
                name: name.into(),
                offset,
                declaration_index,
            };
            browser.reveal(&property);
            browser.select(&property);
            assert_eq!(
                browser.activate_selected(),
                BrowserActivation::EnumNavigated {
                    from: property.clone(),
                    target: target.clone(),
                }
            );
            assert_eq!(
                browser.selected_identity(),
                Some(&BrowserIdentity::Enum(target.clone()))
            );
            assert_eq!(browser.back_navigation(), Some(property.clone()));
            assert_eq!(browser.selected_identity(), Some(&property));
        }

        let property = BrowserIdentity::Property {
            browsed: owner.clone(),
            owner,
            name: "Mode".into(),
            offset: 0x40,
            declaration_index: 1,
        };
        let mut previous_schema_browser = SdkDeclarationBrowser::new(
            Arc::new(previous_schema),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        previous_schema_browser.reveal_identity(&property);
        previous_schema_browser.select(&property);
        assert!(matches!(
            previous_schema_browser.activate_selected(),
            BrowserActivation::EnumNavigated { ref target, .. }
                if target.name == "EMode"
        ));
    }

    #[test]
    fn exact_relationship_navigation_uses_browser_history_without_composition_state() {
        let mut snapshot = declaration_fixture();
        let actor = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        actor.super_cpp_name = Some("ABaseActor".into());
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "BaseActor".into(),
                cpp_name: "ABaseActor".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x40,
                alignment: 8,
                properties: Vec::new(),
                functions: Vec::new(),
            });
        snapshot.populate_test_declaration_relationships();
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
        snapshot.replace_relationships(
            &SdkDeclarationIdentity::Aggregate(actor.clone()),
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Extends,
                SdkDeclarationIdentity::Aggregate(actor.clone()),
                SdkDeclarationIdentity::Aggregate(base.clone()),
            )],
        );
        snapshot.verify().unwrap();
        let relationship = BrowserIdentity::Relationship {
            source: SdkDeclarationIdentity::Aggregate(actor),
            kind: SdkDeclarationRelationshipKind::Extends,
            ordinal: 0,
        };
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );
        browser.reveal_identity(&relationship);
        browser.select(&relationship);

        let activation = browser.activate_selected();
        assert!(
            matches!(
                &activation,
                BrowserActivation::RelationshipNavigated {
                    from,
                    target,
                    kind: SdkDeclarationRelationshipKind::Extends,
                } if *from == relationship && *target == base
            ),
            "{activation:?}"
        );
        assert_eq!(
            browser.selected_identity(),
            Some(&BrowserIdentity::Aggregate(base))
        );
        assert_eq!(browser.back_navigation(), Some(relationship.clone()));
        assert_eq!(browser.selected_identity(), Some(&relationship));
    }

    #[test]
    fn missing_and_ambiguous_enum_targets_are_explicitly_unavailable() {
        let mut snapshot = declaration_fixture();
        let actor = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        for (name, cpp_type, offset) in [
            ("MissingMode", "EUnknown", 0x40),
            ("AmbiguousMode", "EMode", 0x50),
        ] {
            let mut property = actor.properties[0].clone();
            property.name = name.into();
            property.property_class = "EnumProperty".into();
            property.cpp_type = cpp_type.into();
            property.offset = offset;
            actor.properties.push(property);
        }
        snapshot.packages.insert(
            "Other".into(),
            SdkPackage {
                enums: vec![SdkEnum {
                    package: "Other".into(),
                    name: "EMode".into(),
                    cpp_name: "EMode".into(),
                    variants: Vec::new(),
                }],
                ..SdkPackage::default()
            },
        );
        snapshot.populate_test_declaration_relationships();
        snapshot.populate_test_enum_references();
        snapshot.verify().unwrap();
        let owner = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        };
        let mut browser = SdkDeclarationBrowser::new(
            Arc::new(snapshot),
            Arc::new(CanonicalDisplayProjection::raw()),
        );

        for (declaration_index, name, offset, expected) in [
            (1, "MissingMode", 0x40, "no exact enum declaration"),
            (2, "AmbiguousMode", 0x50, "multiple exact enum declarations"),
        ] {
            let property = BrowserIdentity::Property {
                browsed: owner.clone(),
                owner: owner.clone(),
                name: name.into(),
                offset,
                declaration_index,
            };
            browser.reveal_identity(&property);
            browser.select(&property);
            assert!(matches!(
                browser.activate_selected(),
                BrowserActivation::Unavailable(ref diagnostic)
                    if diagnostic.contains(expected)
            ));
            assert_eq!(browser.selected_identity(), Some(&property));
        }
    }
}
