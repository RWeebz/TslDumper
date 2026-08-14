//! Staged promotion for the fixed artifacts owned by a semantic full run.

use anyhow::Context;
use std::path::{Path, PathBuf};

const SDK_REQUIRED: &[&str] = &[
    "DUMP",
    "DUMP_CANONICAL",
    "canonical-name-overlay.json",
    "NamesDump.txt",
    "ObjectsDump.txt",
    "loot-item-evidence.json",
    "sdk-index.json",
];
const SDK_MANAGED: &[&str] = &[
    "DUMP",
    "DUMP_CANONICAL",
    "canonical-name-overlay.json",
    "NamesDump.txt",
    "ObjectsDump.txt",
    "loot-item-evidence.json",
    "sdk-index.json",
    "TslGame_dump.exe",
    "offsets.rs",
    "offsets-provenance.json",
    "offsets-discovery-report.json",
];
const RUNTIME_COMPLETE_REQUIRED: &[&str] = &[
    "sdk-index.json",
    "offsets.rs",
    "offsets-provenance.json",
    "offsets-discovery-report.json",
];
const RUNTIME_INCOMPLETE_REQUIRED: &[&str] = &["sdk-index.json", "offsets-discovery-report.json"];
const RUNTIME_MANAGED: &[&str] = &[
    "sdk-index.json",
    "offsets.rs",
    "offsets-provenance.json",
    "offsets-discovery-report.json",
];

#[derive(Debug)]
pub struct StagingDirectory {
    path: PathBuf,
}

impl StagingDirectory {
    pub fn create(destination: &Path) -> anyhow::Result<Self> {
        let parent = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create semantic output parent {}", parent.display()))?;
        let leaf = destination
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("semantic-output");
        for nonce in 0..1_024u32 {
            let path = parent.join(format!(
                ".{leaf}.dumper-stage-{}-{nonce}",
                std::process::id()
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Err(error).with_context(|| {
                        format!("create semantic staging directory {}", path.display())
                    });
                }
            }
        }
        anyhow::bail!("could not allocate a unique semantic staging directory")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StagingDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn promote_sdk(stage: &Path, destination: &Path, include_pe: bool) -> anyhow::Result<()> {
    let mut required = SDK_REQUIRED.to_vec();
    if include_pe {
        required.push("TslGame_dump.exe");
    }
    promote(stage, destination, SDK_MANAGED, &required)
}

pub fn promote_runtime_complete(stage: &Path, destination: &Path) -> anyhow::Result<()> {
    promote(
        stage,
        destination,
        RUNTIME_MANAGED,
        RUNTIME_COMPLETE_REQUIRED,
    )
}

pub fn promote_runtime_incomplete(stage: &Path, destination: &Path) -> anyhow::Result<()> {
    promote(
        stage,
        destination,
        RUNTIME_MANAGED,
        RUNTIME_INCOMPLETE_REQUIRED,
    )
}

fn promote(
    stage: &Path,
    destination: &Path,
    managed: &[&str],
    required: &[&str],
) -> anyhow::Result<()> {
    promote_impl(stage, destination, managed, required, None)
}

fn promote_impl(
    stage: &Path,
    destination: &Path,
    managed: &[&str],
    required: &[&str],
    fail_after_promotions: Option<usize>,
) -> anyhow::Result<()> {
    for relative in required {
        let source = stage.join(relative);
        if !source.exists() {
            anyhow::bail!(
                "staged managed artifact {} is absent; prior publication remains unchanged",
                source.display()
            );
        }
    }
    std::fs::create_dir_all(destination).with_context(|| {
        format!(
            "create semantic artifact destination {}",
            destination.display()
        )
    })?;
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let leaf = destination
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("semantic-output");
    let backup = (0..1_024u32)
        .map(|nonce| {
            parent.join(format!(
                ".{leaf}.dumper-backup-{}-{nonce}",
                std::process::id()
            ))
        })
        .find(|path| !path.exists())
        .context("allocate managed-artifact rollback directory")?;
    std::fs::create_dir(&backup)
        .with_context(|| format!("create publication rollback directory {}", backup.display()))?;

    let mut backed_up = Vec::<&str>::new();
    let mut promoted = Vec::<&str>::new();
    let result = (|| -> anyhow::Result<()> {
        for relative in managed {
            let target = destination.join(relative);
            if target.exists() {
                std::fs::rename(&target, backup.join(relative)).with_context(|| {
                    format!(
                        "stage prior managed artifact {} for rollback",
                        target.display()
                    )
                })?;
                backed_up.push(relative);
            }
        }
        for relative in required {
            if fail_after_promotions == Some(promoted.len()) {
                anyhow::bail!("injected publication failure after staged promotion")
            }
            let source = stage.join(relative);
            let target = destination.join(relative);
            std::fs::rename(&source, &target).with_context(|| {
                format!(
                    "promote managed artifact {} to {}",
                    source.display(),
                    target.display()
                )
            })?;
            promoted.push(relative);
        }
        Ok(())
    })();

    if let Err(error) = result {
        let mut rollback_errors = Vec::new();
        for relative in promoted.into_iter().rev() {
            let target = destination.join(relative);
            let source = stage.join(relative);
            if let Err(rollback) = std::fs::rename(&target, &source) {
                rollback_errors.push(format!(
                    "return {} to staging: {rollback}",
                    target.display()
                ));
            }
        }
        for relative in backed_up.into_iter().rev() {
            let source = backup.join(relative);
            let target = destination.join(relative);
            if let Err(rollback) = std::fs::rename(&source, &target) {
                rollback_errors.push(format!("restore {}: {rollback}", target.display()));
            }
        }
        let _ = std::fs::remove_dir(&backup);
        if rollback_errors.is_empty() {
            return Err(error).context("managed-artifact promotion rolled back cleanly");
        }
        return Err(error).context(format!(
            "managed-artifact promotion rollback was incomplete: {}",
            rollback_errors.join("; ")
        ));
    }

    std::fs::remove_dir_all(&backup)
        .with_context(|| format!("remove completed publication backup {}", backup.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dumper_managed_publication_{name}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn write_set(root: &Path, marker: &str) {
        std::fs::create_dir_all(root.join("DUMP")).unwrap();
        std::fs::write(root.join("DUMP").join("Game_classes.h"), marker).unwrap();
        std::fs::create_dir_all(root.join("DUMP_CANONICAL")).unwrap();
        std::fs::write(root.join("DUMP_CANONICAL").join("Game_classes.h"), marker).unwrap();
        for relative in [
            "canonical-name-overlay.json",
            "NamesDump.txt",
            "ObjectsDump.txt",
            "loot-item-evidence.json",
            "sdk-index.json",
            "offsets.rs",
            "offsets-provenance.json",
            "offsets-discovery-report.json",
        ] {
            std::fs::write(root.join(relative), marker).unwrap();
        }
    }

    #[test]
    fn forced_sdk_and_runtime_promotion_replace_managed_artifacts_only() {
        let root = root("replace");
        let destination = root.join("out");
        let stage = root.join("stage");
        write_set(&destination, "old");
        std::fs::write(destination.join("notes.txt"), "keep").unwrap();
        write_set(&stage, "new");

        promote_sdk(&stage, &destination, false).unwrap();
        assert_eq!(
            std::fs::read_to_string(destination.join("notes.txt")).unwrap(),
            "keep"
        );
        assert_eq!(
            std::fs::read_to_string(destination.join("DUMP").join("Game_classes.h")).unwrap(),
            "new"
        );
        assert!(!destination.join("offsets.rs").exists());

        // Headless eager runtime capture writes the enriched index back into
        // staging after the durable base SDK index has been promoted.
        std::fs::write(stage.join("sdk-index.json"), "new").unwrap();
        promote_runtime_complete(&stage, &destination).unwrap();
        for relative in [
            "sdk-index.json",
            "offsets.rs",
            "offsets-provenance.json",
            "offsets-discovery-report.json",
        ] {
            assert_eq!(
                std::fs::read_to_string(destination.join(relative)).unwrap(),
                "new"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn incomplete_stage_and_mid_promotion_failure_preserve_prior_managed_set() {
        let root = root("rollback");
        let destination = root.join("out");
        let stage = root.join("stage");
        write_set(&destination, "old");
        std::fs::create_dir_all(&stage).unwrap();
        std::fs::write(stage.join("sdk-index.json"), "new").unwrap();
        assert!(promote_runtime_complete(&stage, &destination).is_err());
        assert_eq!(
            std::fs::read_to_string(destination.join("sdk-index.json")).unwrap(),
            "old"
        );

        for relative in RUNTIME_COMPLETE_REQUIRED {
            std::fs::write(stage.join(relative), "new").unwrap();
        }
        assert!(
            promote_impl(
                &stage,
                &destination,
                RUNTIME_MANAGED,
                RUNTIME_COMPLETE_REQUIRED,
                Some(1),
            )
            .is_err()
        );
        for relative in RUNTIME_COMPLETE_REQUIRED {
            assert_eq!(
                std::fs::read_to_string(destination.join(relative)).unwrap(),
                "old"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
