use crate::canonical_names::{CanonicalDisplayProjection, CanonicalIdentity};
use crate::sdk_snapshot::{
    AggregateIdentity, BoundaryKind, SdkProperty, SdkPropertyIdentity, SdkSelector, SdkSnapshot,
};
use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TraversalDiagnosticCode {
    InvalidPathSyntax,
    MissingOwner,
    AmbiguousOwner,
    MissingProperty,
    AmbiguousProperty,
    StalePropertyIdentity,
    OwnerMismatch,
    BoundaryBlocked,
    MissingInlineTarget,
    OffsetOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraversalDiagnostic {
    pub code: TraversalDiagnosticCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owner_candidates: Vec<AggregateIdentity>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub property_candidates: Vec<SdkPropertyIdentity>,
}

impl TraversalDiagnostic {
    fn new(code: TraversalDiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            step: None,
            owner_candidates: Vec::new(),
            property_candidates: Vec::new(),
        }
    }

    fn at_step(mut self, step: usize) -> Self {
        self.step = Some(step);
        self
    }
}

impl fmt::Display for TraversalDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for TraversalDiagnostic {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraversalStep {
    pub identity: SdkPropertyIdentity,
    pub selector: SdkSelector,
    pub raw_name: String,
    pub display_name: String,
    pub property_class: String,
    pub cpp_type: String,
    pub offset: u32,
    pub accumulated_offset: u64,
    pub element_size: u32,
    pub array_dim: u32,
    pub size: u32,
    pub flags: u64,
    pub bool_mask: Option<u8>,
    pub boundary: BoundaryKind,
    pub target: Option<AggregateIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraversalReport {
    pub root: AggregateIdentity,
    pub steps: Vec<TraversalStep>,
    pub total_offset: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SdkTraversalSession {
    entered: Vec<TraversalStep>,
}

impl SdkTraversalSession {
    pub fn breadcrumbs(&self) -> impl Iterator<Item = &SdkSelector> {
        self.entered.iter().map(|step| &step.selector)
    }

    pub fn accumulated_offset(&self) -> u64 {
        self.entered
            .last()
            .map_or(0, |step| step.accumulated_offset)
    }

    pub fn current_owner(&self) -> Option<&AggregateIdentity> {
        self.entered.last().and_then(|step| step.target.as_ref())
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.entered.is_empty()
    }

    pub fn preview(
        &self,
        index: &SdkSnapshot,
        presentation: &CanonicalDisplayProjection,
        identity: &SdkPropertyIdentity,
    ) -> Result<TraversalStep, TraversalDiagnostic> {
        if let Some(expected) = self.current_owner()
            && &identity.owner != expected
        {
            return Err(TraversalDiagnostic::new(
                TraversalDiagnosticCode::OwnerMismatch,
                format!(
                    "property {} belongs to {}, but the preceding inline target is {expected}",
                    identity.name, identity.owner
                ),
            ));
        }
        let property = property_by_identity(index, identity).ok_or_else(|| {
            TraversalDiagnostic::new(
                TraversalDiagnosticCode::StalePropertyIdentity,
                format!(
                    "exact property identity is absent or stale: {}::{} @ 0x{:X} declaration #{}",
                    identity.owner, identity.name, identity.offset, identity.declaration_index
                ),
            )
        })?;
        let accumulated_offset = self
            .accumulated_offset()
            .checked_add(u64::from(property.offset))
            .ok_or_else(|| {
                TraversalDiagnostic::new(
                    TraversalDiagnosticCode::OffsetOverflow,
                    "composed property offset overflowed u64",
                )
            })?;
        Ok(step_from_property(
            presentation,
            identity.clone(),
            property,
            accumulated_offset,
        ))
    }

    pub fn enter(
        &mut self,
        index: &SdkSnapshot,
        presentation: &CanonicalDisplayProjection,
        identity: &SdkPropertyIdentity,
    ) -> Result<TraversalStep, TraversalDiagnostic> {
        let step = self.preview(index, presentation, identity)?;
        if step.boundary != BoundaryKind::InlineStruct {
            return Err(TraversalDiagnostic::new(
                TraversalDiagnosticCode::BoundaryBlocked,
                step.boundary
                    .composition_block_reason()
                    .unwrap_or("property cannot be composed"),
            ));
        }
        if step.target.is_none() {
            return Err(TraversalDiagnostic::new(
                TraversalDiagnosticCode::MissingInlineTarget,
                "inline struct boundary has no exact target identity",
            ));
        }
        self.entered.push(step.clone());
        Ok(step)
    }

    pub fn finish(
        &self,
        index: &SdkSnapshot,
        presentation: &CanonicalDisplayProjection,
        terminal: &SdkPropertyIdentity,
    ) -> Result<TraversalReport, TraversalDiagnostic> {
        let terminal = self.preview(index, presentation, terminal)?;
        let root = self
            .entered
            .first()
            .map(|step| step.identity.owner.clone())
            .unwrap_or_else(|| terminal.identity.owner.clone());
        let total_offset = terminal.accumulated_offset;
        let mut steps = self.entered.clone();
        steps.push(terminal);
        Ok(TraversalReport {
            root,
            steps,
            total_offset,
        })
    }

    pub fn selectors_with(
        &self,
        index: &SdkSnapshot,
        presentation: &CanonicalDisplayProjection,
        terminal: &SdkPropertyIdentity,
    ) -> Result<Vec<SdkSelector>, TraversalDiagnostic> {
        let terminal = self.preview(index, presentation, terminal)?;
        Ok(self
            .breadcrumbs()
            .cloned()
            .chain(std::iter::once(terminal.selector))
            .collect())
    }

    pub fn back(&mut self) -> bool {
        self.entered.pop().is_some()
    }
}

pub fn traverse_convenience_path(
    index: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
    path: &str,
) -> Result<TraversalReport, TraversalDiagnostic> {
    let segments = path.split("::").collect::<Vec<_>>();
    if segments.len() < 3 || segments.iter().any(|segment| segment.trim().is_empty()) {
        return Err(TraversalDiagnostic::new(
            TraversalDiagnosticCode::InvalidPathSyntax,
            "path must be PACKAGE::OWNER::PROPERTY[::PROPERTY...] with no empty segments",
        ));
    }
    let mut owner = resolve_owner(index, segments[0], segments[1])?;
    let mut session = SdkTraversalSession::default();
    for (step_index, property_name) in segments[2..].iter().enumerate() {
        let identity = resolve_property(index, &owner, property_name)
            .map_err(|diagnostic| diagnostic.at_step(step_index + 1))?;
        if step_index + 1 == segments.len() - 2 {
            return session
                .finish(index, presentation, &identity)
                .map_err(|diagnostic| diagnostic.at_step(step_index + 1));
        }
        let step = session
            .enter(index, presentation, &identity)
            .map_err(|diagnostic| diagnostic.at_step(step_index + 1))?;
        owner = step
            .target
            .expect("shared traversal enters only an exact inline target");
    }
    unreachable!("validated convenience paths contain at least one property")
}

pub fn traverse_exact_path(
    index: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
    identities: &[SdkPropertyIdentity],
) -> Result<TraversalReport, TraversalDiagnostic> {
    let Some((terminal, intermediates)) = identities.split_last() else {
        return Err(TraversalDiagnostic::new(
            TraversalDiagnosticCode::InvalidPathSyntax,
            "exact property identity path is empty",
        ));
    };
    let mut session = SdkTraversalSession::default();
    for (step_index, identity) in intermediates.iter().enumerate() {
        session
            .enter(index, presentation, identity)
            .map_err(|diagnostic| diagnostic.at_step(step_index + 1))?;
    }
    session
        .finish(index, presentation, terminal)
        .map_err(|diagnostic| diagnostic.at_step(identities.len()))
}

pub fn traverse_selector_path(
    index: &SdkSnapshot,
    presentation: &CanonicalDisplayProjection,
    selectors: &[SdkSelector],
) -> Result<TraversalReport, TraversalDiagnostic> {
    if selectors.is_empty() {
        return Err(TraversalDiagnostic::new(
            TraversalDiagnosticCode::InvalidPathSyntax,
            "declaration path is empty",
        ));
    }
    let mut session = SdkTraversalSession::default();
    for (step_index, selector) in selectors.iter().enumerate() {
        if selector.package.trim().is_empty()
            || selector.owner.trim().is_empty()
            || selector.property.trim().is_empty()
        {
            return Err(TraversalDiagnostic::new(
                TraversalDiagnosticCode::InvalidPathSyntax,
                format!("path step {} is incomplete", step_index + 1),
            )
            .at_step(step_index + 1));
        }
        let owner = AggregateIdentity {
            package: selector.package.clone(),
            owner_kind: selector.owner_kind,
            owner: selector.owner.clone(),
        };
        if let Some(expected) = session.current_owner()
            && &owner != expected
        {
            return Err(TraversalDiagnostic::new(
                TraversalDiagnosticCode::OwnerMismatch,
                format!(
                    "path step {} must declare {} reached by the preceding inline struct",
                    step_index + 1,
                    expected
                ),
            )
            .at_step(step_index + 1));
        }
        let identity = resolve_property(index, &owner, &selector.property)
            .map_err(|diagnostic| diagnostic.at_step(step_index + 1))?;
        if step_index + 1 == selectors.len() {
            return session
                .finish(index, presentation, &identity)
                .map_err(|diagnostic| diagnostic.at_step(step_index + 1));
        }
        session
            .enter(index, presentation, &identity)
            .map_err(|diagnostic| diagnostic.at_step(step_index + 1))?;
    }
    unreachable!("non-empty selector paths return from their terminal step")
}

pub fn resolve_owner(
    index: &SdkSnapshot,
    package: &str,
    owner: &str,
) -> Result<AggregateIdentity, TraversalDiagnostic> {
    let candidates = index
        .aggregates()
        .map(|aggregate| aggregate.identity())
        .filter(|identity| identity.package == package && identity.owner == owner)
        .collect::<Vec<_>>();
    match candidates.as_slice() {
        [identity] => Ok(identity.clone()),
        [] => Err(TraversalDiagnostic::new(
            TraversalDiagnosticCode::MissingOwner,
            format!("SDK index has no aggregate named {package}::{owner}"),
        )),
        _ => {
            let mut diagnostic = TraversalDiagnostic::new(
                TraversalDiagnosticCode::AmbiguousOwner,
                format!(
                    "{package}::{owner} resolves to {} aggregate identities",
                    candidates.len()
                ),
            );
            diagnostic.owner_candidates = candidates;
            Err(diagnostic)
        }
    }
}

pub fn resolve_property(
    index: &SdkSnapshot,
    owner: &AggregateIdentity,
    name: &str,
) -> Result<SdkPropertyIdentity, TraversalDiagnostic> {
    let candidates = index
        .aggregate(owner)
        .into_iter()
        .flat_map(|aggregate| aggregate.properties.iter().enumerate())
        .filter(|(_, property)| property.name == name)
        .map(|(declaration_index, property)| SdkPropertyIdentity {
            owner: owner.clone(),
            name: property.name.clone(),
            offset: property.offset,
            declaration_index: u32::try_from(declaration_index).unwrap_or(u32::MAX),
        })
        .collect::<Vec<_>>();
    match candidates.as_slice() {
        [identity] => Ok(identity.clone()),
        [] => Err(TraversalDiagnostic::new(
            TraversalDiagnosticCode::MissingProperty,
            format!("{owner} has no direct property named {name}"),
        )),
        _ => {
            let mut diagnostic = TraversalDiagnostic::new(
                TraversalDiagnosticCode::AmbiguousProperty,
                format!(
                    "{owner}::{name} resolves to {} declarations in the direct property set",
                    candidates.len()
                ),
            );
            diagnostic.property_candidates = candidates;
            Err(diagnostic)
        }
    }
}

fn property_by_identity<'a>(
    index: &'a SdkSnapshot,
    identity: &SdkPropertyIdentity,
) -> Option<&'a SdkProperty> {
    let declaration_index = usize::try_from(identity.declaration_index).ok()?;
    let property = index
        .aggregate(&identity.owner)?
        .properties
        .get(declaration_index)?;
    (property.name == identity.name && property.offset == identity.offset).then_some(property)
}

fn step_from_property(
    presentation: &CanonicalDisplayProjection,
    identity: SdkPropertyIdentity,
    property: &SdkProperty,
    accumulated_offset: u64,
) -> TraversalStep {
    let display_name = presentation
        .display(&CanonicalIdentity::Property {
            owner: identity.owner.clone(),
            raw_name: property.name.clone(),
            offset: property.offset,
        })
        .unwrap_or(&property.name)
        .to_owned();
    TraversalStep {
        selector: SdkSelector {
            package: identity.owner.package.clone(),
            owner_kind: identity.owner.owner_kind,
            owner: identity.owner.owner.clone(),
            property: property.name.clone(),
        },
        identity,
        raw_name: property.name.clone(),
        display_name,
        property_class: property.property_class.clone(),
        cpp_type: property.cpp_type.clone(),
        offset: property.offset,
        accumulated_offset,
        element_size: property.element_size,
        array_dim: property.array_dim,
        size: property.size,
        flags: property.flags,
        bool_mask: property.bool_mask,
        boundary: property.normalized_type.boundary,
        target: property.normalized_type.target.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{
        AggregateKind, NormalizedType, SdkAggregate, SdkPackage, SdkProperty,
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
                            Some(cache.clone()),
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
    fn convenience_and_exact_paths_share_the_same_composition() {
        let index = fixture();
        let presentation = CanonicalDisplayProjection::raw();
        let convenience = traverse_convenience_path(
            &index,
            &presentation,
            "Engine::PlayerCameraManager::*6335449dc4::*46fa0679ed::FOV",
        )
        .unwrap();
        let identities = convenience
            .steps
            .iter()
            .map(|step| step.identity.clone())
            .collect::<Vec<_>>();
        let exact = traverse_exact_path(&index, &presentation, &identities).unwrap();

        assert_eq!(convenience, exact);
        assert_eq!(exact.total_offset, 0x1790);
        assert_eq!(
            exact
                .steps
                .iter()
                .map(|step| step.offset)
                .collect::<Vec<_>>(),
            [0x1770, 0x10, 0x10]
        );
        assert_eq!(exact.steps[1].target.as_ref().unwrap().owner, "*3fa18c2864");
    }

    #[test]
    fn convenience_resolution_fails_closed_with_exact_candidates() {
        let mut index = fixture();
        let owner = &mut index.packages.get_mut("Engine").unwrap().classes[0];
        owner.properties.push(owner.properties[0].clone());

        let error = traverse_convenience_path(
            &index,
            &CanonicalDisplayProjection::raw(),
            "Engine::PlayerCameraManager::*6335449dc4::FOV",
        )
        .unwrap_err();

        assert_eq!(error.code, TraversalDiagnosticCode::AmbiguousProperty);
        assert_eq!(error.step, Some(1));
        assert_eq!(error.property_candidates.len(), 2);
        assert_eq!(error.property_candidates[0].declaration_index, 0);
        assert_eq!(error.property_candidates[1].declaration_index, 1);
    }
}
