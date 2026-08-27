//! Capture request and output-profile contracts.
//!
//! A request tells the deep capture operation what artifact contract to satisfy;
//! it never exposes the internal bootstrap or registry-stage ordering.  The
//! first milestone intentionally defers skeletal and trajectory discoveries
//! without silently treating their omissions as values.

use crate::runtime_selection::{RuntimeDiscoveryRequest, RuntimeDiscoveryTargetId};
use crate::sdk_snapshot::{
    BootstrapDiscoveryId, BuildIdentity, CandidateAccounting, CaptureId, DiscoveryOutcome,
    RuntimeDiscoveryRecord, RuntimeOffsetId, SdkProvenance, SdkSnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Source-owned operational limits for one live capture. These bounds are not
/// engine ABI and are intentionally absent from detached layout evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureSafetyPolicy {
    pub max_object_slots: u32,
    pub max_name_elements: u32,
    pub max_name_payload_bytes: usize,
    pub max_walk_batch_slots: usize,
    pub max_link_walk_nodes: usize,
    pub max_uobject_read_bytes: usize,
}

impl CaptureSafetyPolicy {
    pub const fn current() -> Self {
        Self {
            max_object_slots: 4_000_000,
            max_name_elements: 10_000_000,
            max_name_payload_bytes: 1_024,
            max_walk_batch_slots: crate::memory::MAX_WALK_BATCH_SLOTS,
            // The reviewed 2026-07-27 build has one validated, acyclic
            // UStruct.Children chain with 204 nodes. Keep a power-of-two
            // ceiling above that observed maximum while remaining bounded.
            max_link_walk_nodes: 256,
            max_uobject_read_bytes: 1024 * 1024,
        }
    }

    pub fn validate_object_count(self, count: u32) -> anyhow::Result<()> {
        if count == 0 || count > self.max_object_slots {
            anyhow::bail!(
                "GObjects count {count} is outside capture safety policy 1..={}",
                self.max_object_slots
            );
        }
        Ok(())
    }

    pub fn validate_name_count(self, count: u32) -> anyhow::Result<()> {
        if count == 0 || count > self.max_name_elements {
            anyhow::bail!(
                "GNames element count {count} is outside capture safety policy 1..={}",
                self.max_name_elements
            );
        }
        Ok(())
    }

    pub fn validate_name_payload_bytes(self, bytes: usize) -> anyhow::Result<()> {
        if bytes > self.max_name_payload_bytes {
            anyhow::bail!(
                "GNames payload length {bytes} exceeds capture safety policy {} bytes",
                self.max_name_payload_bytes
            );
        }
        Ok(())
    }

    pub fn validate_walk_batch(self, slots: usize) -> anyhow::Result<()> {
        if slots == 0 || slots > self.max_walk_batch_slots {
            anyhow::bail!(
                "registry walk batch {slots} is outside capture safety policy 1..={}",
                self.max_walk_batch_slots
            );
        }
        Ok(())
    }
}

impl Default for CaptureSafetyPolicy {
    fn default() -> Self {
        Self::current()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputProfile {
    FirstMilestone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionalCapability {
    BoneArray,
    TrajectoryGravityZ,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeSampling {
    pub component_sample_limit: usize,
    pub temporal_interval_millis: u64,
}

impl Default for RuntimeSampling {
    fn default() -> Self {
        Self {
            component_sample_limit: 4_096,
            temporal_interval_millis: 50,
        }
    }
}

impl RuntimeSampling {
    pub fn validate(self) -> anyhow::Result<()> {
        if !(2..=4_096).contains(&self.component_sample_limit) {
            anyhow::bail!("runtime component sample limit must be between 2 and 4096");
        }
        if !(50..=10_000).contains(&self.temporal_interval_millis) {
            anyhow::bail!("runtime temporal interval must be between 50 and 10000 milliseconds");
        }
        Ok(())
    }
}

impl OptionalCapability {
    pub fn runtime_id(self) -> RuntimeOffsetId {
        match self {
            Self::BoneArray => RuntimeOffsetId::BoneArray,
            Self::TrajectoryGravityZ => RuntimeOffsetId::TrajectoryGravityZ,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureRequest {
    pub profile: OutputProfile,
    #[serde(default)]
    pub requested_optional: BTreeSet<OptionalCapability>,
    #[serde(default)]
    pub runtime_sampling: RuntimeSampling,
    #[serde(default)]
    pub runtime_discovery: RuntimeDiscoveryRequest,
}

impl Default for CaptureRequest {
    fn default() -> Self {
        Self::first_milestone()
    }
}

impl CaptureRequest {
    pub fn first_milestone() -> Self {
        Self {
            profile: OutputProfile::FirstMilestone,
            requested_optional: BTreeSet::new(),
            runtime_sampling: RuntimeSampling::default(),
            runtime_discovery: RuntimeDiscoveryRequest::fixed_first_milestone(),
        }
    }

    #[cfg(test)]
    pub fn sdk_only() -> Self {
        Self {
            profile: OutputProfile::FirstMilestone,
            requested_optional: BTreeSet::new(),
            runtime_sampling: RuntimeSampling::default(),
            runtime_discovery: RuntimeDiscoveryRequest::empty(),
        }
    }

    /// Capture every Runtime Discovery Target supported by the closed target
    /// registry before detached Runtime Publication Selection begins.
    pub fn eager_runtime() -> Self {
        Self {
            profile: OutputProfile::FirstMilestone,
            requested_optional: BTreeSet::new(),
            runtime_sampling: RuntimeSampling::default(),
            runtime_discovery: RuntimeDiscoveryRequest::all_supported(),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn requesting(mut self, capability: OptionalCapability) -> Self {
        self.requested_optional.insert(capability);
        self
    }

    pub fn with_runtime_sampling(mut self, sampling: RuntimeSampling) -> Self {
        self.runtime_sampling = sampling;
        self
    }

    pub fn requirements(&self) -> ProfileRequirements {
        ProfileRequirements::for_profile(self.profile)
    }

    pub fn should_run(&self, id: RuntimeOffsetId) -> bool {
        let requested_target = match id {
            RuntimeOffsetId::GWorld => !self.runtime_discovery.is_empty(),
            RuntimeOffsetId::ActorsArray => self
                .runtime_discovery
                .includes(RuntimeDiscoveryTargetId::ActorList),
            RuntimeOffsetId::ActorsForGc => self
                .runtime_discovery
                .includes(RuntimeDiscoveryTargetId::ActorGcList),
            RuntimeOffsetId::GameInstance
            | RuntimeOffsetId::LocalPlayers
            | RuntimeOffsetId::PlayerController => self
                .runtime_discovery
                .includes(RuntimeDiscoveryTargetId::PlayerController),
            RuntimeOffsetId::AcknowledgedPawn | RuntimeOffsetId::ControllerPawn => self
                .runtime_discovery
                .includes(RuntimeDiscoveryTargetId::LocalPawn),
            RuntimeOffsetId::PlayerCameraManager => self
                .runtime_discovery
                .includes(RuntimeDiscoveryTargetId::CameraManager),
            RuntimeOffsetId::RootComponent => self
                .runtime_discovery
                .includes(RuntimeDiscoveryTargetId::RootComponent),
            RuntimeOffsetId::ComponentToWorld | RuntimeOffsetId::RootComponentTranslation => self
                .runtime_discovery
                .includes(RuntimeDiscoveryTargetId::ComponentTransform),
            RuntimeOffsetId::ComponentVelocity => false,
            // Code-anchored native detector (reflected TimeTillExplosion sibling
            // proves the ATslProjectile owner); attempted eagerly and produces a
            // typed omission when the projectile cluster is absent.
            RuntimeOffsetId::ProjectileExplodeState => true,
            // Code-anchored native detector (UItem override-float getter/setter
            // cluster pins the ItemDefinition pointer offset); attempted eagerly
            // and produces a typed omission when the getter cluster is absent.
            RuntimeOffsetId::ItemDefinition => true,
            RuntimeOffsetId::BoneArray
            | RuntimeOffsetId::TrajectoryGravityZ
            | RuntimeOffsetId::WeaponPrivateField
            | RuntimeOffsetId::ActiveScopeSide
            | RuntimeOffsetId::TimeSeconds
            | RuntimeOffsetId::MortarRotation
            | RuntimeOffsetId::MortarEntity => false,
        };
        requested_target
            || self
                .requested_optional
                .iter()
                .any(|capability| capability.runtime_id() == id)
    }

    /// Explicitly requested capabilities that this milestone does not support
    /// become typed omissions in the detached result.  They are deliberately
    /// not required by the profile and cannot acquire an old/default value.
    pub fn deferred_omissions(&self, provenance: &SdkProvenance) -> Vec<RuntimeDiscoveryRecord> {
        self.requested_optional
            .iter()
            .map(|capability| {
                unsupported_optional_record(
                    capability.runtime_id(),
                    provenance.build.clone(),
                    provenance.capture_id.clone(),
                    format!(
                        "{:?} is explicitly deferred by the {:?} output profile; no value was selected",
                        capability,
                        self.profile
                    ),
                )
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRequirements {
    pub required_bootstrap: BTreeSet<BootstrapDiscoveryId>,
    /// Core publication gate. Runtime enrichment is attempted separately and
    /// degrades atomically to `None` when any complete branch is unavailable.
    pub required_runtime: BTreeSet<RuntimeOffsetId>,
    pub enrichment_runtime: BTreeSet<RuntimeOffsetId>,
    pub deferred_runtime: BTreeSet<RuntimeOffsetId>,
}

impl ProfileRequirements {
    pub fn for_profile(profile: OutputProfile) -> Self {
        match profile {
            OutputProfile::FirstMilestone => Self {
                required_bootstrap: [
                    BootstrapDiscoveryId::Decrypt,
                    BootstrapDiscoveryId::GNames,
                    BootstrapDiscoveryId::GObjects,
                    BootstrapDiscoveryId::UObjectLayout,
                    BootstrapDiscoveryId::ReflectionLayout,
                ]
                .into_iter()
                .collect(),
                required_runtime: [RuntimeOffsetId::GWorld].into_iter().collect(),
                enrichment_runtime: [
                    RuntimeOffsetId::ActorsArray,
                    RuntimeOffsetId::GameInstance,
                    RuntimeOffsetId::LocalPlayers,
                    RuntimeOffsetId::PlayerController,
                ]
                .into_iter()
                .collect(),
                deferred_runtime: [
                    RuntimeOffsetId::BoneArray,
                    RuntimeOffsetId::TrajectoryGravityZ,
                ]
                .into_iter()
                .collect(),
            },
        }
    }

    /// Verify complete profile readiness from detached evidence.  This is used
    /// both at the LiveCapture boundary and by detached artifact generation so
    /// neither path can substitute a historical/default value.
    pub fn require_accepted(&self, snapshot: &SdkSnapshot) -> anyhow::Result<()> {
        snapshot.verify()?;
        let mut blocked = Vec::new();
        for id in &self.required_bootstrap {
            let Some(record) = snapshot
                .bootstrap_discoveries
                .iter()
                .find(|record| record.id() == *id)
            else {
                blocked.push(format!("bootstrap {id:?}: missing record"));
                continue;
            };
            if record.is_unique() {
                continue;
            }
            blocked.push(format!("bootstrap {id:?}: {}", record.status_name()));
        }
        if let Some(crate::sdk_snapshot::BootstrapDiscoveryRecord::UObjectLayout(evidence)) =
            snapshot
                .bootstrap_discoveries
                .iter()
                .find(|record| record.id() == BootstrapDiscoveryId::UObjectLayout)
        {
            match evidence.outcome.value() {
                Some(value)
                    if value.name_index_decoder.is_some()
                        && value.name_number_decoder.is_some()
                        && value.name_index_decoder != value.name_number_decoder
                        && !value.secondary_name_enabled
                        && value.name_index_offset != value.name_number_offset => {}
                Some(_) => blocked.push(
                    "bootstrap UObjectLayout: independently accepted, role-distinct FName-index and FName-number decoder evidence is incomplete"
                        .into(),
                ),
                None => {}
            }
        }
        for id in &self.required_runtime {
            let Some(record) = snapshot
                .runtime_discoveries
                .iter()
                .find(|record| record.id == *id)
            else {
                blocked.push(format!("runtime {id:?}: missing record"));
                continue;
            };
            if matches!(record.outcome, DiscoveryOutcome::Unique { .. }) {
                continue;
            }
            blocked.push(format!("runtime {id:?}: {:?}", record.outcome.status()));
        }
        if !blocked.is_empty() {
            anyhow::bail!(
                "output profile is not complete; required current-capture discoveries were not accepted:\n{}",
                blocked.join("\n")
            );
        }
        Ok(())
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_required_runtime(&self, id: RuntimeOffsetId) -> bool {
        self.required_runtime.contains(&id)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_enrichment_runtime(&self, id: RuntimeOffsetId) -> bool {
        self.enrichment_runtime.contains(&id)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_deferred_runtime(&self, id: RuntimeOffsetId) -> bool {
        self.deferred_runtime.contains(&id)
    }
}

/// A small constructor used by integrations that need an omission before a
/// full snapshot exists.  It has no selected value and carries the root
/// identity so normal detached verification can validate it later.
pub fn unsupported_optional_record(
    id: RuntimeOffsetId,
    build: BuildIdentity,
    capture_id: CaptureId,
    diagnostic: impl Into<String>,
) -> RuntimeDiscoveryRecord {
    RuntimeDiscoveryRecord {
        id,
        outcome: DiscoveryOutcome::Unsupported {
            diagnostic: diagnostic.into(),
        },
        build,
        capture_id,
        runtime_refresh_id: None,
        accounting: CandidateAccounting {
            examined: 0,
            viable: 0,
            accepted: 0,
        },
        anchors: Vec::new(),
        validations: Vec::new(),
        dependencies: Vec::new(),
        path: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_capture_safety_policy_has_reviewed_registry_boundaries() {
        let policy = CaptureSafetyPolicy::current();

        assert_eq!(policy.max_object_slots, 4_000_000);
        assert_eq!(policy.max_name_payload_bytes, 1_024);
        assert_eq!(policy.max_link_walk_nodes, 256);
        assert!(policy.validate_object_count(4_000_000).is_ok());
        assert!(policy.validate_object_count(4_000_001).is_err());
        assert!(policy.validate_name_payload_bytes(1_024).is_ok());
        assert!(policy.validate_name_payload_bytes(1_025).is_err());
    }

    #[test]
    fn first_milestone_requires_only_included_runtime_results() {
        let requirements = CaptureRequest::first_milestone().requirements();
        assert!(requirements.is_required_runtime(RuntimeOffsetId::GWorld));
        assert!(requirements.is_enrichment_runtime(RuntimeOffsetId::ActorsArray));
        assert!(requirements.is_enrichment_runtime(RuntimeOffsetId::GameInstance));
        assert!(requirements.is_enrichment_runtime(RuntimeOffsetId::LocalPlayers));
        assert!(requirements.is_enrichment_runtime(RuntimeOffsetId::PlayerController));
        assert!(!requirements.is_required_runtime(RuntimeOffsetId::ComponentVelocity));
        assert!(!requirements.is_enrichment_runtime(RuntimeOffsetId::ComponentVelocity));
        assert!(!requirements.is_required_runtime(RuntimeOffsetId::BoneArray));
        assert!(!requirements.is_required_runtime(RuntimeOffsetId::TrajectoryGravityZ));
        assert!(requirements.is_deferred_runtime(RuntimeOffsetId::BoneArray));
        assert!(
            !requirements
                .required_runtime
                .contains(&RuntimeOffsetId::BoneArray)
        );
    }

    #[test]
    fn runtime_sampling_is_configurable_inside_hard_safety_bounds() {
        RuntimeSampling {
            component_sample_limit: 32,
            temporal_interval_millis: 100,
        }
        .validate()
        .unwrap();
        assert!(
            RuntimeSampling {
                component_sample_limit: 1,
                temporal_interval_millis: 100,
            }
            .validate()
            .is_err()
        );
        assert!(
            RuntimeSampling {
                component_sample_limit: 32,
                temporal_interval_millis: 10_001,
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn requested_deferred_capabilities_are_visible_typed_omissions() {
        let provenance = SdkProvenance {
            build: BuildIdentity {
                game_version: "fixture".into(),
                module: crate::engine::ModuleIdentity {
                    timestamp: 1,
                    image_size: 1,
                },
            },
            capture_id: CaptureId::new("fixture-capture").unwrap(),
        };
        let request = CaptureRequest::first_milestone()
            .requesting(OptionalCapability::BoneArray)
            .requesting(OptionalCapability::TrajectoryGravityZ);
        let omissions = request.deferred_omissions(&provenance);
        assert_eq!(
            omissions
                .iter()
                .map(|record| record.id)
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                RuntimeOffsetId::BoneArray,
                RuntimeOffsetId::TrajectoryGravityZ
            ])
        );
        assert!(omissions.iter().all(|record| {
            matches!(record.outcome, DiscoveryOutcome::Unsupported { .. })
                && record.outcome.value().is_none()
                && record.accounting.accepted == 0
        }));
    }

    #[test]
    fn deferred_omissions_do_not_block_but_a_required_omission_does() {
        let provenance = SdkProvenance {
            build: BuildIdentity {
                game_version: "fixture".into(),
                module: crate::engine::ModuleIdentity {
                    timestamp: 1,
                    image_size: 0x10_000,
                },
            },
            capture_id: CaptureId::new("profile-fixture").unwrap(),
        };
        let (bootstrap_discoveries, mut runtime_discoveries) =
            crate::sdk_snapshot::test_required_discoveries(&provenance, 0x100, 0x200, 0x300, 0x400);
        for id in [
            RuntimeOffsetId::BoneArray,
            RuntimeOffsetId::TrajectoryGravityZ,
        ] {
            let record = runtime_discoveries
                .iter_mut()
                .find(|record| record.id == id)
                .unwrap();
            record.outcome = DiscoveryOutcome::Unsupported {
                diagnostic: "explicitly deferred fixture capability".into(),
            };
            record.accounting = CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            };
            record.path = None;
        }
        let mut snapshot = SdkSnapshot {
            schema_version: crate::sdk_snapshot::SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance,
            runtime_refresh_id: Some(
                crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-profile-v1").unwrap(),
            ),
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: Default::default(),
            bootstrap_discoveries,
            runtime_discoveries,
            runtime_request: RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        snapshot.bind_runtime_refresh_epoch(
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-profile-v1").unwrap(),
        );
        CaptureRequest::first_milestone()
            .requirements()
            .require_accepted(&snapshot)
            .unwrap();

        let required = snapshot
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == RuntimeOffsetId::GWorld)
            .unwrap();
        required.outcome = DiscoveryOutcome::Missing {
            diagnostic: "fixture world missing".into(),
        };
        required.accounting = CandidateAccounting {
            examined: 1,
            viable: 0,
            accepted: 0,
        };
        required.path = None;
        assert!(
            CaptureRequest::first_milestone()
                .requirements()
                .require_accepted(&snapshot)
                .is_err()
        );
    }

    #[test]
    fn selected_requests_run_only_their_dependency_closed_runtime_detectors() {
        let local_pawn = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::LocalPawn].into_iter().collect(),
            Default::default(),
        )
        .unwrap();
        let request = CaptureRequest::sdk_only();
        assert!(!request.should_run(RuntimeOffsetId::GWorld));

        let request = CaptureRequest {
            runtime_discovery: local_pawn,
            ..CaptureRequest::sdk_only()
        };
        for id in [
            RuntimeOffsetId::GWorld,
            RuntimeOffsetId::GameInstance,
            RuntimeOffsetId::LocalPlayers,
            RuntimeOffsetId::PlayerController,
            RuntimeOffsetId::AcknowledgedPawn,
            RuntimeOffsetId::ControllerPawn,
        ] {
            assert!(request.should_run(id), "{id:?} should be dependency-closed");
        }
        for id in [
            RuntimeOffsetId::ActorsArray,
            RuntimeOffsetId::PlayerCameraManager,
            RuntimeOffsetId::RootComponent,
            RuntimeOffsetId::ComponentToWorld,
            RuntimeOffsetId::RootComponentTranslation,
        ] {
            assert!(!request.should_run(id), "{id:?} was not requested");
        }
    }

    #[test]
    fn eager_runtime_attempts_every_closed_target_once() {
        let request = CaptureRequest::eager_runtime();
        assert_eq!(
            request.runtime_discovery.selected_targets,
            RuntimeDiscoveryTargetId::ALL.into_iter().collect()
        );
        for id in [
            RuntimeOffsetId::GWorld,
            RuntimeOffsetId::ActorsArray,
            RuntimeOffsetId::ActorsForGc,
            RuntimeOffsetId::GameInstance,
            RuntimeOffsetId::LocalPlayers,
            RuntimeOffsetId::PlayerController,
            RuntimeOffsetId::AcknowledgedPawn,
            RuntimeOffsetId::ControllerPawn,
            RuntimeOffsetId::PlayerCameraManager,
            RuntimeOffsetId::RootComponent,
            RuntimeOffsetId::ComponentToWorld,
            RuntimeOffsetId::RootComponentTranslation,
        ] {
            assert!(request.should_run(id), "{id:?} was not eagerly requested");
        }
    }
}
