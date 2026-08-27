//! Closed request and outcome contracts for selector-driven runtime discovery.
//!
//! The manifest stores only semantic target IDs and compatibility choices.
//! Dependency expansion is deterministic and happens before a live attachment;
//! resolved offsets, recipes, and ephemeral addresses never enter the request.

use crate::sdk_snapshot::{
    BuildIdentity, CandidateAccounting, CaptureId, DiscoveryOutcome, RuntimeOffsetId,
    RuntimeRefreshId, RuntimeTargetRecipe, SemanticAnchor, ValidationEvidence,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeDiscoveryTargetId {
    ActorList,
    ActorGcList,
    PlayerController,
    LocalPawn,
    CameraManager,
    RootComponent,
    ComponentTransform,
    ProjectileExplodeState,
    ItemDefinition,
}

impl RuntimeDiscoveryTargetId {
    pub const ALL: [Self; 9] = [
        Self::ActorList,
        Self::ActorGcList,
        Self::PlayerController,
        Self::LocalPawn,
        Self::CameraManager,
        Self::RootComponent,
        Self::ComponentTransform,
        Self::ProjectileExplodeState,
        Self::ItemDefinition,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ActorList => "Actor List",
            Self::ActorGcList => "Actor GC List",
            Self::PlayerController => "Player Controller",
            Self::LocalPawn => "Local Pawn",
            Self::CameraManager => "Camera Manager",
            Self::RootComponent => "Root Component",
            Self::ComponentTransform => "Component Transform",
            Self::ProjectileExplodeState => "Projectile Explode State",
            Self::ItemDefinition => "Item Definition",
        }
    }

    pub fn direct_dependencies(self) -> &'static [Self] {
        match self {
            Self::ActorGcList => &[Self::ActorList],
            Self::LocalPawn | Self::CameraManager => &[Self::PlayerController],
            Self::RootComponent => &[Self::ActorList],
            Self::ComponentTransform => &[Self::ActorList],
            // Code-anchored native offset: proven from `.text` against a reflected
            // sibling, so it needs no traversal-target prerequisite.
            Self::ActorList
            | Self::PlayerController
            | Self::ProjectileExplodeState
            | Self::ItemDefinition => &[],
        }
    }

    pub fn canonical_aliases(self) -> &'static [&'static str] {
        match self {
            Self::ActorList => &["CURRENT_LEVEL", "ACTOR_CONTAINER", "ACTORS_ARRAY"],
            Self::ActorGcList => &[],
            Self::PlayerController => &["GAME_INSTANCE", "LOCAL_PLAYERS", "PLAYER_CONTROLLER"],
            Self::LocalPawn => &["LOCAL_PAWN", "CONTROLLER_PAWN"],
            Self::CameraManager => &["PLAYER_CAMERA_MANAGER"],
            Self::RootComponent => &["ROOT_COMPONENT"],
            Self::ComponentTransform => &["COMPONENT_TO_WORLD", "ACTOR_ROOT_COMPONENT_POSITION"],
            Self::ProjectileExplodeState => &["EXPLODE_STATE"],
            Self::ItemDefinition => &["ITEM_DEFINITION"],
        }
    }

    pub fn recipe_symbol(self) -> &'static str {
        match self {
            Self::ActorList => "ACTOR_LIST_RECIPE",
            Self::ActorGcList => "ACTOR_GC_LIST_RECIPE",
            Self::PlayerController => "PLAYER_CONTROLLER_RECIPE",
            Self::LocalPawn => "LOCAL_PAWN_RECIPE",
            Self::CameraManager => "CAMERA_MANAGER_RECIPE",
            Self::RootComponent => "ROOT_COMPONENT_RECIPE",
            Self::ComponentTransform => "COMPONENT_TRANSFORM_RECIPE",
            Self::ProjectileExplodeState => "EXPLODE_STATE_RECIPE",
            Self::ItemDefinition => "ITEM_DEFINITION_RECIPE",
        }
    }

    pub fn required_discoveries(self) -> &'static [RuntimeOffsetId] {
        match self {
            Self::ActorList => &[RuntimeOffsetId::ActorsArray],
            Self::ActorGcList => &[RuntimeOffsetId::ActorsArray, RuntimeOffsetId::ActorsForGc],
            Self::PlayerController => &[
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
            ],
            Self::LocalPawn => &[
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
                RuntimeOffsetId::AcknowledgedPawn,
                RuntimeOffsetId::ControllerPawn,
            ],
            Self::CameraManager => &[
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
                RuntimeOffsetId::PlayerCameraManager,
            ],
            Self::RootComponent => &[RuntimeOffsetId::ActorsArray, RuntimeOffsetId::RootComponent],
            Self::ComponentTransform => &[
                RuntimeOffsetId::ActorsArray,
                RuntimeOffsetId::ComponentToWorld,
                RuntimeOffsetId::RootComponentTranslation,
            ],
            Self::ProjectileExplodeState => &[RuntimeOffsetId::ProjectileExplodeState],
            Self::ItemDefinition => &[RuntimeOffsetId::ItemDefinition],
        }
    }

    /// Discoveries owned by this target after its target-level prerequisites
    /// have been published separately. This keeps dependency closure from
    /// duplicating complete prerequisite recipes inside every consumer target.
    pub fn own_discoveries(self) -> &'static [RuntimeOffsetId] {
        match self {
            Self::ActorList => &[RuntimeOffsetId::ActorsArray],
            Self::ActorGcList => &[RuntimeOffsetId::ActorsForGc],
            Self::PlayerController => &[
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
            ],
            Self::LocalPawn => &[
                RuntimeOffsetId::AcknowledgedPawn,
                RuntimeOffsetId::ControllerPawn,
            ],
            Self::CameraManager => &[RuntimeOffsetId::PlayerCameraManager],
            Self::RootComponent => &[RuntimeOffsetId::RootComponent],
            Self::ComponentTransform => &[
                RuntimeOffsetId::ComponentToWorld,
                RuntimeOffsetId::RootComponentTranslation,
            ],
            Self::ProjectileExplodeState => &[RuntimeOffsetId::ProjectileExplodeState],
            Self::ItemDefinition => &[RuntimeOffsetId::ItemDefinition],
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeCompatibilityOptions {
    #[serde(default)]
    pub local_player_alias: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeDiscoveryRequest {
    pub selected_targets: BTreeSet<RuntimeDiscoveryTargetId>,
    pub expanded_targets: BTreeSet<RuntimeDiscoveryTargetId>,
    pub compatibility: RuntimeCompatibilityOptions,
}

impl RuntimeDiscoveryRequest {
    pub fn compile(
        selected_targets: BTreeSet<RuntimeDiscoveryTargetId>,
        compatibility: RuntimeCompatibilityOptions,
    ) -> anyhow::Result<Self> {
        let dependencies = RuntimeDiscoveryTargetId::ALL
            .into_iter()
            .map(|target| (target, target.direct_dependencies().to_vec()))
            .collect();
        compile_with_dependencies(selected_targets, compatibility, &dependencies)
    }

    pub fn empty() -> Self {
        Self::compile(BTreeSet::new(), RuntimeCompatibilityOptions::default())
            .expect("the closed target graph is acyclic")
    }

    pub fn fixed_first_milestone() -> Self {
        Self::compile(
            [
                RuntimeDiscoveryTargetId::ActorList,
                RuntimeDiscoveryTargetId::PlayerController,
            ]
            .into_iter()
            .collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .expect("the closed target graph is acyclic")
    }

    /// The eager semantic-capture plan. Publication selection is detached and
    /// may choose any subset of these already-attempted target outcomes.
    pub fn all_supported() -> Self {
        Self::compile(
            RuntimeDiscoveryTargetId::ALL.into_iter().collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .expect("the closed target graph is acyclic")
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        let normalized = Self::compile(self.selected_targets.clone(), self.compatibility)?;
        if &normalized != self {
            anyhow::bail!("runtime target request is not dependency-closed or canonically ordered");
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.selected_targets.is_empty()
    }

    pub fn requests(&self, target: RuntimeDiscoveryTargetId) -> bool {
        self.selected_targets.contains(&target)
    }

    pub fn includes(&self, target: RuntimeDiscoveryTargetId) -> bool {
        self.expanded_targets.contains(&target)
    }

    pub fn prerequisites(&self, target: RuntimeDiscoveryTargetId) -> Vec<RuntimeDiscoveryTargetId> {
        let mut output = BTreeSet::new();
        collect_dependencies(
            target,
            &closed_dependencies(),
            &mut BTreeSet::new(),
            &mut output,
        )
        .expect("the closed target graph is acyclic");
        output.into_iter().collect()
    }
}

fn closed_dependencies() -> BTreeMap<RuntimeDiscoveryTargetId, Vec<RuntimeDiscoveryTargetId>> {
    RuntimeDiscoveryTargetId::ALL
        .into_iter()
        .map(|target| (target, target.direct_dependencies().to_vec()))
        .collect()
}

fn compile_with_dependencies(
    selected_targets: BTreeSet<RuntimeDiscoveryTargetId>,
    compatibility: RuntimeCompatibilityOptions,
    dependencies: &BTreeMap<RuntimeDiscoveryTargetId, Vec<RuntimeDiscoveryTargetId>>,
) -> anyhow::Result<RuntimeDiscoveryRequest> {
    let mut expanded_targets = BTreeSet::new();
    for target in &selected_targets {
        collect_dependencies(
            *target,
            dependencies,
            &mut BTreeSet::new(),
            &mut expanded_targets,
        )?;
        expanded_targets.insert(*target);
    }
    Ok(RuntimeDiscoveryRequest {
        selected_targets,
        expanded_targets,
        compatibility,
    })
}

fn collect_dependencies(
    target: RuntimeDiscoveryTargetId,
    dependencies: &BTreeMap<RuntimeDiscoveryTargetId, Vec<RuntimeDiscoveryTargetId>>,
    visiting: &mut BTreeSet<RuntimeDiscoveryTargetId>,
    output: &mut BTreeSet<RuntimeDiscoveryTargetId>,
) -> anyhow::Result<()> {
    if !visiting.insert(target) {
        anyhow::bail!(
            "Runtime Discovery Target dependency graph contains a cycle at {}",
            target.label()
        );
    }
    let direct = dependencies
        .get(&target)
        .ok_or_else(|| anyhow::anyhow!("unknown Runtime Discovery Target dependency node"))?;
    for dependency in direct {
        collect_dependencies(*dependency, dependencies, visiting, output)?;
        output.insert(*dependency);
    }
    visiting.remove(&target);
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeTargetOutcomeRecord {
    pub target: RuntimeDiscoveryTargetId,
    pub outcome: DiscoveryOutcome<RuntimeTargetRecipe>,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
    /// The Runtime Catalog Refresh attempt that produced this target outcome.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_refresh_id: Option<RuntimeRefreshId>,
    pub accounting: CandidateAccounting,
    pub anchors: Vec<SemanticAnchor>,
    pub validations: Vec<ValidationEvidence>,
    pub dependencies: Vec<RuntimeDiscoveryTargetId>,
    #[serde(default)]
    pub blocked_by: Vec<RuntimeTargetBlocker>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum RuntimeTargetBlocker {
    Target(RuntimeDiscoveryTargetId),
    Discovery(RuntimeOffsetId),
}

impl RuntimeTargetOutcomeRecord {
    pub fn validate(
        &self,
        request: &RuntimeDiscoveryRequest,
        root_build: &BuildIdentity,
        root_capture_id: &CaptureId,
        _prior_targets: &BTreeSet<RuntimeDiscoveryTargetId>,
    ) -> anyhow::Result<()> {
        if !request.requests(self.target) {
            anyhow::bail!(
                "SDK index contains an outcome for unrequested target {}",
                self.target.label()
            );
        }
        if &self.build != root_build || &self.capture_id != root_capture_id {
            anyhow::bail!(
                "Runtime Discovery Target {} has stale build/capture identity",
                self.target.label()
            );
        }
        let expected_dependencies = self.target.direct_dependencies();
        if self.dependencies != expected_dependencies {
            anyhow::bail!(
                "Runtime Discovery Target {} does not retain its canonical dependency set",
                self.target.label()
            );
        }
        self.accounting
            .validate(self.outcome.status(), self.target.label())?;
        match &self.outcome {
            DiscoveryOutcome::Unique { value } => {
                if !self.blocked_by.is_empty()
                    || self.anchors.is_empty()
                    || self.validations.is_empty()
                {
                    anyhow::bail!(
                        "accepted Runtime Discovery Target {} has incomplete evidence",
                        self.target.label()
                    );
                }
                value.validate_for(self.target, root_build)?;
            }
            DiscoveryOutcome::Missing { diagnostic }
            | DiscoveryOutcome::Ambiguous { diagnostic }
            | DiscoveryOutcome::Unsupported { diagnostic }
            | DiscoveryOutcome::ReadFailed { diagnostic } => {
                if diagnostic.trim().is_empty() {
                    anyhow::bail!(
                        "Runtime Discovery Target {} has an empty omission diagnostic",
                        self.target.label()
                    );
                }
                if !self.blocked_by.is_empty()
                    && !matches!(&self.outcome, DiscoveryOutcome::Unsupported { .. })
                {
                    anyhow::bail!(
                        "dependency-blocked Runtime Discovery Target {} must be unsupported",
                        self.target.label()
                    );
                }
                for blocker in &self.blocked_by {
                    match blocker {
                        RuntimeTargetBlocker::Target(target)
                            if self.dependencies.contains(target) => {}
                        RuntimeTargetBlocker::Discovery(RuntimeOffsetId::GWorld) => {}
                        _ => {
                            anyhow::bail!(
                                "Runtime Discovery Target {} names a non-prerequisite blocker",
                                self.target.label()
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_expands_dependencies_deterministically() {
        let request = RuntimeDiscoveryRequest::compile(
            [
                RuntimeDiscoveryTargetId::RootComponent,
                RuntimeDiscoveryTargetId::LocalPawn,
            ]
            .into_iter()
            .collect(),
            RuntimeCompatibilityOptions {
                local_player_alias: true,
            },
        )
        .unwrap();
        assert_eq!(
            request.expanded_targets,
            [
                RuntimeDiscoveryTargetId::ActorList,
                RuntimeDiscoveryTargetId::PlayerController,
                RuntimeDiscoveryTargetId::LocalPawn,
                RuntimeDiscoveryTargetId::RootComponent,
            ]
            .into_iter()
            .collect()
        );
        request.validate().unwrap();
    }

    #[test]
    fn actor_gc_list_is_a_distinct_target_with_actor_list_as_its_prerequisite() {
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::ActorGcList]
                .into_iter()
                .collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();

        assert_eq!(
            request.expanded_targets,
            [
                RuntimeDiscoveryTargetId::ActorList,
                RuntimeDiscoveryTargetId::ActorGcList,
            ]
            .into_iter()
            .collect()
        );
        assert!(
            RuntimeDiscoveryTargetId::ActorGcList
                .canonical_aliases()
                .is_empty()
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ActorGcList.recipe_symbol(),
            "ACTOR_GC_LIST_RECIPE"
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ActorGcList.required_discoveries(),
            [RuntimeOffsetId::ActorsArray, RuntimeOffsetId::ActorsForGc]
        );
        request.validate().unwrap();
    }

    #[test]
    fn component_transform_is_dependency_closed_and_owns_two_runtime_discoveries() {
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::ComponentTransform]
                .into_iter()
                .collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();

        assert_eq!(
            request.expanded_targets,
            [
                RuntimeDiscoveryTargetId::ActorList,
                RuntimeDiscoveryTargetId::ComponentTransform,
            ]
            .into_iter()
            .collect()
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ComponentTransform.canonical_aliases(),
            ["COMPONENT_TO_WORLD", "ACTOR_ROOT_COMPONENT_POSITION"]
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ComponentTransform.recipe_symbol(),
            "COMPONENT_TRANSFORM_RECIPE"
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ComponentTransform.own_discoveries(),
            [
                RuntimeOffsetId::ComponentToWorld,
                RuntimeOffsetId::RootComponentTranslation,
            ]
        );
        request.validate().unwrap();
    }

    #[test]
    fn projectile_explode_state_is_a_standalone_code_anchored_target() {
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::ProjectileExplodeState]
                .into_iter()
                .collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();

        // No traversal prerequisite: the target expands to itself only.
        assert_eq!(
            request.expanded_targets,
            [RuntimeDiscoveryTargetId::ProjectileExplodeState]
                .into_iter()
                .collect()
        );
        assert!(
            RuntimeDiscoveryTargetId::ProjectileExplodeState
                .direct_dependencies()
                .is_empty()
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ProjectileExplodeState.canonical_aliases(),
            ["EXPLODE_STATE"]
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ProjectileExplodeState.recipe_symbol(),
            "EXPLODE_STATE_RECIPE"
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ProjectileExplodeState.own_discoveries(),
            [RuntimeOffsetId::ProjectileExplodeState]
        );
        assert_eq!(
            RuntimeDiscoveryTargetId::ProjectileExplodeState.required_discoveries(),
            [RuntimeOffsetId::ProjectileExplodeState]
        );
        request.validate().unwrap();
    }

    #[test]
    fn request_compiler_rejects_dependency_cycles() {
        let dependencies = BTreeMap::from([
            (
                RuntimeDiscoveryTargetId::ActorList,
                vec![RuntimeDiscoveryTargetId::RootComponent],
            ),
            (
                RuntimeDiscoveryTargetId::RootComponent,
                vec![RuntimeDiscoveryTargetId::ActorList],
            ),
            (RuntimeDiscoveryTargetId::PlayerController, vec![]),
            (RuntimeDiscoveryTargetId::LocalPawn, vec![]),
            (RuntimeDiscoveryTargetId::CameraManager, vec![]),
            (RuntimeDiscoveryTargetId::ComponentTransform, vec![]),
        ]);
        let error = compile_with_dependencies(
            [RuntimeDiscoveryTargetId::RootComponent]
                .into_iter()
                .collect(),
            RuntimeCompatibilityOptions::default(),
            &dependencies,
        )
        .unwrap_err();
        assert!(error.to_string().contains("cycle"));
    }
}
