use crate::canonical_names::CanonicalDisplayProjection;
use crate::sdk_browser::{
    BrowserIdentity, BrowserRowKind, BrowserWork, DeclarationKind, KindScope, SdkDeclarationBrowser,
};
use crate::sdk_snapshot::{
    AggregateIdentity, BuildIdentity, SdkEnumIdentity, SdkFunctionIdentity, SdkPropertyIdentity,
    SdkSnapshot,
};
use crate::sdk_traversal::{
    TraversalDiagnostic, TraversalReport, traverse_convenience_path, traverse_exact_path,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const SDK_QUERY_SCHEMA_VERSION: u32 = 1;
pub const MAX_SEARCH_LIMIT: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SdkQueryContext {
    pub sdk_schema_version: u32,
    pub authority: String,
    pub capture_id: String,
    pub build: BuildIdentity,
}

impl SdkQueryContext {
    fn from_index(index: &SdkSnapshot) -> Self {
        Self {
            sdk_schema_version: index.schema_version,
            authority: index.authority_model.label().into(),
            capture_id: index.provenance.capture_id.as_str().into(),
            build: index.provenance.build.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SdkQueryIdentity {
    Aggregate {
        identity: AggregateIdentity,
    },
    Enum {
        identity: SdkEnumIdentity,
    },
    Property {
        browsed: AggregateIdentity,
        identity: SdkPropertyIdentity,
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
}

impl SdkQueryIdentity {
    fn from_browser(identity: BrowserIdentity) -> Option<Self> {
        match identity {
            BrowserIdentity::Aggregate(identity) => Some(Self::Aggregate { identity }),
            BrowserIdentity::Enum(identity) => Some(Self::Enum { identity }),
            BrowserIdentity::Property {
                browsed,
                owner,
                name,
                offset,
                declaration_index,
            } => Some(Self::Property {
                browsed,
                identity: SdkPropertyIdentity {
                    owner,
                    name,
                    offset,
                    declaration_index,
                },
            }),
            BrowserIdentity::Function {
                browsed,
                identity,
                declaration_index,
            } => Some(Self::Function {
                browsed,
                identity,
                declaration_index,
            }),
            BrowserIdentity::EnumVariant {
                enumeration,
                name,
                value,
                declaration_index,
            } => Some(Self::EnumVariant {
                enumeration,
                name,
                value,
                declaration_index,
            }),
            BrowserIdentity::PackagePath(_)
            | BrowserIdentity::ExactPackage(_)
            | BrowserIdentity::Metaclass(_)
            | BrowserIdentity::Relationship { .. }
            | BrowserIdentity::DeclarationSection { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchResult {
    pub identity: SdkQueryIdentity,
    pub declaration_kind: String,
    pub package: String,
    pub owner: Option<AggregateIdentity>,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SearchWork {
    pub descendants_visited: usize,
    pub relationships_scanned: usize,
    pub row_identities_projected: usize,
    pub search_candidates_examined: usize,
    pub rows_formatted: usize,
    pub maximum_returned_range: usize,
}

impl From<BrowserWork> for SearchWork {
    fn from(work: BrowserWork) -> Self {
        Self {
            descendants_visited: work.descendants_visited,
            relationships_scanned: work.relationships_scanned,
            row_identities_projected: work.row_identities_projected,
            search_candidates_examined: work.search_candidates_examined,
            rows_formatted: work.rows_formatted,
            maximum_returned_range: work.maximum_returned_range,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchReport {
    pub context: SdkQueryContext,
    pub query: String,
    pub result_offset: usize,
    pub result_limit: usize,
    pub total_results: usize,
    pub results: Vec<SearchResult>,
    pub work: SearchWork,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TraversalInput {
    ConveniencePath { path: String },
    ExactIdentityPath { identity_count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraversalQueryReport {
    pub context: SdkQueryContext,
    pub input: TraversalInput,
    pub traversal: TraversalReport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "command", content = "data", rename_all = "snake_case")]
pub enum SdkQueryResult {
    Search(SearchReport),
    Traverse(TraversalQueryReport),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SdkQueryFailure {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traversal: Option<TraversalDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SdkQueryOutput {
    Ok {
        schema_version: u32,
        #[serde(flatten)]
        result: SdkQueryResult,
    },
    Error {
        schema_version: u32,
        command: String,
        error: SdkQueryFailure,
    },
}

impl SdkQueryOutput {
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error { .. })
    }

    pub fn to_json_pretty(&self) -> anyhow::Result<String> {
        serde_json::to_string_pretty(self).map_err(Into::into)
    }

    pub fn render_text(&self) -> String {
        match self {
            Self::Ok {
                result: SdkQueryResult::Search(report),
                ..
            } => render_search_text(report),
            Self::Ok {
                result: SdkQueryResult::Traverse(report),
                ..
            } => render_traversal_text(report),
            Self::Error { command, error, .. } => {
                let mut text = format!("{command} failed [{}]: {}", error.code, error.message);
                if let Some(diagnostic) = &error.traversal {
                    for candidate in &diagnostic.owner_candidates {
                        text.push_str(&format!("\n  candidate owner: {candidate}"));
                    }
                    for candidate in &diagnostic.property_candidates {
                        text.push_str(&format!(
                            "\n  candidate property: {}::{} @ 0x{:X} declaration #{}",
                            candidate.owner,
                            candidate.name,
                            candidate.offset,
                            candidate.declaration_index
                        ));
                    }
                }
                text
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExactTraversalRequest {
    pub steps: Vec<SdkPropertyIdentity>,
}

pub fn search(
    index: Arc<SdkSnapshot>,
    presentation: Arc<CanonicalDisplayProjection>,
    query: String,
    kind_scope: KindScope,
    result_offset: usize,
    result_limit: usize,
) -> SdkQueryOutput {
    if query.trim().is_empty() {
        return request_error("search", "empty_query", "search query cannot be empty");
    }
    if result_limit == 0 {
        return request_error(
            "search",
            "invalid_limit",
            "search limit must be greater than zero",
        );
    }
    if result_limit > MAX_SEARCH_LIMIT {
        return request_error(
            "search",
            "limit_too_large",
            format!("search limit cannot exceed {MAX_SEARCH_LIMIT}"),
        );
    }
    let context = SdkQueryContext::from_index(&index);
    let mut browser = SdkDeclarationBrowser::new(index, presentation);
    browser.set_kind_scope(kind_scope);
    browser.set_search(query.clone());
    let view = browser.view(result_offset, result_limit);
    let results = view
        .rows
        .into_iter()
        .take(result_limit)
        .filter_map(|row| match row.kind {
            BrowserRowKind::SearchResult {
                target,
                package,
                owner,
                declaration_kind,
            } => Some(SearchResult {
                identity: SdkQueryIdentity::from_browser(target)?,
                declaration_kind: declaration_kind_name(declaration_kind).into(),
                package,
                owner,
                label: row.label,
            }),
            _ => None,
        })
        .collect();
    SdkQueryOutput::Ok {
        schema_version: SDK_QUERY_SCHEMA_VERSION,
        result: SdkQueryResult::Search(SearchReport {
            context,
            query,
            result_offset,
            result_limit,
            total_results: view.total_rows,
            results,
            work: view.work.into(),
        }),
    }
}

pub fn traverse_convenience(
    index: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
    path: String,
) -> SdkQueryOutput {
    match traverse_convenience_path(index, presentation, &path) {
        Ok(traversal) => {
            traversal_success(index, TraversalInput::ConveniencePath { path }, traversal)
        }
        Err(diagnostic) => traversal_error(diagnostic),
    }
}

pub fn traverse_exact(
    index: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
    request: ExactTraversalRequest,
) -> SdkQueryOutput {
    match traverse_exact_path(index, presentation, &request.steps) {
        Ok(traversal) => traversal_success(
            index,
            TraversalInput::ExactIdentityPath {
                identity_count: request.steps.len(),
            },
            traversal,
        ),
        Err(diagnostic) => traversal_error(diagnostic),
    }
}

fn traversal_success(
    index: &SdkSnapshot,
    input: TraversalInput,
    traversal: TraversalReport,
) -> SdkQueryOutput {
    SdkQueryOutput::Ok {
        schema_version: SDK_QUERY_SCHEMA_VERSION,
        result: SdkQueryResult::Traverse(TraversalQueryReport {
            context: SdkQueryContext::from_index(index),
            input,
            traversal,
        }),
    }
}

fn traversal_error(diagnostic: TraversalDiagnostic) -> SdkQueryOutput {
    SdkQueryOutput::Error {
        schema_version: SDK_QUERY_SCHEMA_VERSION,
        command: "traverse".into(),
        error: SdkQueryFailure {
            code: "traversal_failed".into(),
            message: diagnostic.message.clone(),
            traversal: Some(diagnostic),
        },
    }
}

pub fn request_error(command: &str, code: &str, message: impl Into<String>) -> SdkQueryOutput {
    let message = message.into();
    SdkQueryOutput::Error {
        schema_version: SDK_QUERY_SCHEMA_VERSION,
        command: command.into(),
        error: SdkQueryFailure {
            code: code.into(),
            message,
            traversal: None,
        },
    }
}

fn render_search_text(report: &SearchReport) -> String {
    let mut lines = vec![
        format!(
            "SDK {} · {} · capture {} · build {}",
            report.context.sdk_schema_version,
            report.context.authority,
            report.context.capture_id,
            report.context.build.game_version
        ),
        format!(
            "Search {:?}: {} total, showing {} from {}",
            report.query,
            report.total_results,
            report.results.len(),
            report.result_offset
        ),
    ];
    lines.extend(
        report
            .results
            .iter()
            .enumerate()
            .map(|(index, result)| format!("[{}] {}", report.result_offset + index, result.label)),
    );
    lines.join("\n")
}

fn render_traversal_text(report: &TraversalQueryReport) -> String {
    let mut lines = vec![
        format!(
            "SDK {} · {} · capture {} · build {}",
            report.context.sdk_schema_version,
            report.context.authority,
            report.context.capture_id,
            report.context.build.game_version
        ),
        format!("Root: {}", report.traversal.root),
    ];
    lines.extend(
        report
            .traversal
            .steps
            .iter()
            .enumerate()
            .map(|(index, step)| {
                let target = step
                    .target
                    .as_ref()
                    .map(|target| format!(" -> {target}"))
                    .unwrap_or_default();
                format!(
                    "[{}] {}::{} +0x{:X} = 0x{:X} : {} [{:?}]{}",
                    index + 1,
                    step.identity.owner,
                    step.raw_name,
                    step.offset,
                    step.accumulated_offset,
                    step.cpp_type,
                    step.boundary,
                    target
                )
            }),
    );
    lines.push(format!(
        "Total offset: 0x{:X}",
        report.traversal.total_offset
    ));
    lines.join("\n")
}

fn declaration_kind_name(kind: DeclarationKind) -> &'static str {
    match kind {
        DeclarationKind::Class => "class",
        DeclarationKind::Struct => "struct",
        DeclarationKind::Enum => "enum",
        DeclarationKind::Property => "property",
        DeclarationKind::Function => "function",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{
        AggregateKind, BoundaryKind, NormalizedType, SdkAggregate, SdkPackage, SdkProperty,
    };
    use std::collections::BTreeMap;

    fn property(
        name: &str,
        cpp_type: &str,
        offset: u32,
        boundary: BoundaryKind,
        target: Option<AggregateIdentity>,
    ) -> SdkProperty {
        SdkProperty {
            name: name.into(),
            property_class: "FixtureProperty".into(),
            cpp_type: cpp_type.into(),
            offset,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType { boundary, target },
        }
    }

    fn aggregate(
        package: &str,
        kind: AggregateKind,
        name: &str,
        properties: Vec<SdkProperty>,
    ) -> SdkAggregate {
        SdkAggregate {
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
            size: 0x2000,
            alignment: 8,
            properties,
            functions: Vec::new(),
        }
    }

    fn fixture() -> SdkSnapshot {
        let cache = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Struct,
            owner: "*9d56dd3f63".into(),
        };
        let pov = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Struct,
            owner: "*3fa18c2864".into(),
        };
        SdkSnapshot {
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![aggregate(
                        "Engine",
                        AggregateKind::Class,
                        "PlayerCameraManager",
                        vec![property(
                            "*6335449dc4",
                            "F_9d56dd3f63",
                            0x1770,
                            BoundaryKind::InlineStruct,
                            Some(cache),
                        )],
                    )],
                    structs: vec![
                        aggregate(
                            "Engine",
                            AggregateKind::Struct,
                            "*9d56dd3f63",
                            vec![property(
                                "*46fa0679ed",
                                "F_3fa18c2864",
                                0x10,
                                BoundaryKind::InlineStruct,
                                Some(pov),
                            )],
                        ),
                        aggregate(
                            "Engine",
                            AggregateKind::Struct,
                            "*3fa18c2864",
                            vec![property("FOV", "float", 0x10, BoundaryKind::Scalar, None)],
                        ),
                    ],
                    ..SdkPackage::default()
                },
            )]),
            ..SdkSnapshot::default()
        }
    }

    #[test]
    fn json_is_the_authoritative_search_contract_with_exact_identity() {
        let output = search(
            Arc::new(fixture()),
            Arc::new(CanonicalDisplayProjection::raw()),
            "owner:PlayerCameraManager property:6335449dc4".into(),
            KindScope::all(),
            0,
            10,
        );
        let json = serde_json::to_value(&output).unwrap();

        assert_eq!(json["status"], "ok");
        assert_eq!(json["command"], "search");
        assert_eq!(json["data"]["total_results"], 1);
        assert_eq!(
            json["data"]["results"][0]["identity"]["identity"]["offset"],
            0x1770
        );
        assert!(
            json["data"]["results"][0]["label"]
                .as_str()
                .unwrap()
                .contains("-> struct Engine::*9d56dd3f63")
        );
    }

    #[test]
    fn search_rejects_empty_and_unbounded_requests_as_structured_json() {
        for (query, limit, code) in [
            ("", 10, "empty_query"),
            ("fov", 0, "invalid_limit"),
            ("fov", MAX_SEARCH_LIMIT + 1, "limit_too_large"),
        ] {
            let output = search(
                Arc::new(fixture()),
                Arc::new(CanonicalDisplayProjection::raw()),
                query.into(),
                KindScope::all(),
                0,
                limit,
            );
            let json = serde_json::to_value(output).unwrap();
            assert_eq!(json["status"], "error");
            assert_eq!(json["error"]["code"], code);
        }
    }

    #[test]
    fn text_and_exact_json_inputs_render_the_same_typed_traversal() {
        let index = fixture();
        let presentation = CanonicalDisplayProjection::raw();
        let convenience = traverse_convenience(
            &index,
            &presentation,
            "Engine::PlayerCameraManager::*6335449dc4::*46fa0679ed::FOV".into(),
        );
        let SdkQueryOutput::Ok {
            result: SdkQueryResult::Traverse(convenience_report),
            ..
        } = &convenience
        else {
            panic!("expected successful traversal")
        };
        let exact = traverse_exact(
            &index,
            &presentation,
            ExactTraversalRequest {
                steps: convenience_report
                    .traversal
                    .steps
                    .iter()
                    .map(|step| step.identity.clone())
                    .collect(),
            },
        );
        let SdkQueryOutput::Ok {
            result: SdkQueryResult::Traverse(exact_report),
            ..
        } = exact
        else {
            panic!("expected exact traversal")
        };

        assert_eq!(convenience_report.traversal, exact_report.traversal);
        assert_eq!(exact_report.traversal.total_offset, 0x1790);
        let text = convenience.render_text();
        assert!(text.contains("+0x1770 = 0x1770"));
        assert!(text.contains("+0x10 = 0x1780"));
        assert!(text.contains("+0x10 = 0x1790"));
        assert!(text.contains("Total offset: 0x1790"));
    }

    #[test]
    fn ambiguous_convenience_input_returns_structured_exact_candidates() {
        let mut index = fixture();
        let owner = &mut index.packages.get_mut("Engine").unwrap().classes[0];
        owner.properties.push(owner.properties[0].clone());

        let output = traverse_convenience(
            &index,
            &CanonicalDisplayProjection::raw(),
            "Engine::PlayerCameraManager::*6335449dc4::FOV".into(),
        );
        let json = serde_json::to_value(output).unwrap();

        assert_eq!(json["status"], "error");
        assert_eq!(json["command"], "traverse");
        assert_eq!(json["error"]["traversal"]["code"], "ambiguous_property");
        assert_eq!(
            json["error"]["traversal"]["property_candidates"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
}
