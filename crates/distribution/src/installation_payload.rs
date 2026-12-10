use anyhow::{Result, ensure};
use rl_protocol::*;
use std::path::{Path, PathBuf};
pub(crate) struct Payload {
    stage: tempfile::TempDir,
    target: PathBuf,
}
pub(crate) fn prepare(
    source: &Path,
    root: &Path,
    signed: Option<&(SignedRelease, ReleaseManifest)>,
) -> Result<Payload> {
    let version = env!("CARGO_PKG_VERSION");
    let versions = root.join("versions");
    std::fs::create_dir_all(&versions)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&versions)?;
    for name in RELEASE_COMPONENTS {
        let file = signed.and_then(|(_, m)| m.files.iter().find(|f| f.name == *name));
        copy_component(&source.join(name), &stage.path().join(name), file)?;
    }
    if let Some((envelope, _)) = signed {
        rl_maps::atomic_json(&stage.path().join("release.json"), envelope)?;
    }
    Ok(Payload {
        stage,
        target: versions.join(version),
    })
}
pub(crate) fn copy_component(
    source: &Path,
    target: &Path,
    file: Option<&ReleaseFile>,
) -> Result<()> {
    rl_maps::reject_reparse(source)?;
    rl_maps::bounded_copy(
        source,
        target,
        file.map(|f| f.size).unwrap_or(512 * 1024 * 1024),
    )?;
    if let Some(file) = file {
        ensure!(
            std::fs::metadata(target)?.len() == file.size
                && rl_maps::hash_file(target)? == file.sha256,
            "Installation component does not match signed manifest: {}",
            file.name
        );
    }
    Ok(())
}
impl Payload {
    pub fn activate(self) -> Result<PathBuf> {
        let Self { stage, target } = self;
        let versions = target.parent().unwrap();

        if target.exists() {
            rl_maps::reject_reparse(&target)?;
            let equal = RELEASE_COMPONENTS
                .iter()
                .all(|name| same_bytes(&target.join(name), &stage.path().join(name)))
                && (!stage.path().join("release.json").exists()
                    || same_bytes(
                        &target.join("release.json"),
                        &stage.path().join("release.json"),
                    ));
            if equal {
                return Ok(target);
            }
            let previous = versions.join(format!(".repair-{}", uuid::Uuid::new_v4()));
            std::fs::rename(&target, &previous)?;
            if let Err(error) = std::fs::rename(stage.path(), &target) {
                let _ = std::fs::rename(previous, &target);
                return Err(error.into());
            }
        } else {
            std::fs::rename(stage.path(), &target)?;
        }
        Ok(target)
    }
}

fn same_bytes(left: &Path, right: &Path) -> bool {
    rl_maps::hash_file(left)
        .is_ok_and(|hash| rl_maps::hash_file(right).is_ok_and(|other| hash == other))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_only_the_bytes_identified_by_the_signed_component() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("rl-setup.exe");
        std::fs::write(&source, b"candidate contents")?;
        let component = ReleaseFile {
            name: "rl-setup.exe".into(),
            sha256: rl_maps::hash_file(&source)?,
            size: std::fs::metadata(&source)?.len(),
            url: None,
        };
        copy_component(&source, &dir.path().join("valid"), Some(&component))?;
        std::fs::write(&source, b"modified contents!")?;
        assert_eq!(std::fs::metadata(&source)?.len(), component.size);
        assert!(copy_component(&source, &dir.path().join("modified"), Some(&component)).is_err());
        std::fs::write(&source, b"short")?;
        assert!(copy_component(&source, &dir.path().join("truncated"), Some(&component)).is_err());
        Ok(())
    }
}
