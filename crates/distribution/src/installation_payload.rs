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
    signed: Option<&ReleaseManifest>,
) -> Result<Payload> {
    let version = env!("CARGO_PKG_VERSION");
    let versions = root.join("versions");
    std::fs::create_dir_all(&versions)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&versions)?;
    for name in RELEASE_COMPONENTS {
        let file = signed.and_then(|m| m.files.iter().find(|f| f.name == *name));
        rl_maps::reject_reparse(&source.join(name))?;
        rl_maps::bounded_copy(
            &source.join(name),
            &stage.path().join(name),
            file.map(|f| f.size).unwrap_or(512 * 1024 * 1024),
        )?;
        if let Some(file) = file {
            ensure!(
                std::fs::metadata(stage.path().join(name))?.len() == file.size
                    && rl_maps::hash_file(&stage.path().join(name))? == file.sha256,
                "Installation component does not match signed manifest: {name}"
            );
        }
    }
    Ok(Payload {
        stage,
        target: versions.join(version),
    })
}
impl Payload {
    pub fn activate(self) -> Result<PathBuf> {
        let Self { stage, target } = self;
        let versions = target.parent().unwrap();

        if target.exists() {
            rl_maps::reject_reparse(&target)?;
            let equal = RELEASE_COMPONENTS.iter().all(|name| {
                rl_maps::hash_file(&target.join(name)).ok()
                    == rl_maps::hash_file(&stage.path().join(name)).ok()
            });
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
