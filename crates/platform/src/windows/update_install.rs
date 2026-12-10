use anyhow::{Result, ensure};
use rl_protocol::*;
use std::path::Path;
pub fn apply(
    config: &crate::BrokerConfig,
    stage: &str,
    envelope: &SignedRelease,
) -> Result<String> {
    let publisher = configured_publisher()?
        .ok_or_else(|| anyhow::anyhow!("This development build has no publisher trust key"))?;
    let root = Path::new(&config.install_root);
    let mut state = read_state(root)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let m = verify_release(envelope, &publisher.public_key, now, state.highest_sequence)?;
    let stage = Path::new(stage).canonicalize()?;
    let allowed = Path::new(&config.user_data_root)
        .join("updates")
        .canonicalize()?;
    ensure!(
        stage.starts_with(&allowed),
        "Update source is outside the user update cache"
    );
    rl_maps::reject_reparse(&stage)?;
    let versions = root.join("versions");
    let destination = versions.join(&m.version);
    ensure!(!destination.exists(), "Release directory already exists");
    let temporary = tempfile::Builder::new()
        .prefix(".stage-")
        .tempdir_in(&versions)?;
    let temp = temporary.path();
    for file in &m.files {
        let source = stage.join(&file.name);
        rl_maps::reject_reparse(&source)?;
        ensure!(
            std::fs::metadata(&source)?.len() == file.size,
            "Component size mismatch"
        );
        rl_maps::bounded_copy(&source, &temp.join(&file.name), file.size)?;
        ensure!(
            rl_maps::hash_file(&temp.join(&file.name))? == file.sha256,
            "Component hash mismatch"
        );
    }
    rl_maps::atomic_json(&temp.join("release.json"), envelope)?;
    super::security::protect_directory(temp)?;
    std::fs::rename(temp, &destination)?;
    state.previous = Some(state.active.clone());
    state.active = m.version.clone();
    state.highest_sequence = m.sequence;
    state.pending_health = true;
    rl_maps::atomic_json(&root.join("active.json"), &state)?;
    Ok(m.version)
}
pub fn read_state(root: &Path) -> Result<ActivationState> {
    let s: ActivationState =
        serde_json::from_reader(std::fs::File::open(root.join("active.json"))?)?;
    ensure!(semver_valid(&s.active), "Invalid active version");
    if let Some(v) = &s.previous {
        ensure!(semver_valid(v), "Invalid rollback version");
    }
    Ok(s)
}
fn semver_valid(v: &str) -> bool {
    v.len() <= 40 && semver::Version::parse(v).is_ok_and(|v| v.pre.is_empty() && v.build.is_empty())
}
pub fn healthy(root: &Path, version: &str) -> Result<()> {
    let mut state = read_state(root)?;
    ensure!(
        state.active == version,
        "Health report is for another release"
    );
    state.pending_health = false;
    rl_maps::atomic_json(&root.join("active.json"), &state)
}
pub fn rollback(root: &Path) -> Result<()> {
    let mut state = read_state(root)?;
    ensure!(
        state.pending_health,
        "Only an unqualified activation can roll back automatically"
    );
    let old = state
        .previous
        .take()
        .ok_or_else(|| anyhow::anyhow!("No healthy rollback version"))?;
    state.active = old;
    state.pending_health = false;
    rl_maps::atomic_json(&root.join("active.json"), &state)
}

#[cfg(test)]
mod tests;
