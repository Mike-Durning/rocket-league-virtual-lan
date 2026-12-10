use anyhow::{Context, Result, ensure};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) fn target(root: &Path) -> Result<PathBuf> {
    let result = Command::new("cargo")
        .args(["metadata", "--no-deps", "--locked", "--format-version", "1"])
        .current_dir(root)
        .output()?;
    ensure!(
        result.status.success(),
        "Cargo could not resolve the workspace target directory: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    Ok(PathBuf::from(
        metadata["target_directory"]
            .as_str()
            .context("Cargo metadata omitted its target directory")?,
    ))
}

pub(crate) fn packages(root: &Path) -> PathBuf {
    root.join(".local/packages")
}

pub(crate) fn distribution(root: &Path) -> PathBuf {
    packages(root)
        .join("distribution")
        .join(env!("CARGO_PKG_VERSION"))
}

pub(crate) fn qualification(root: &Path) -> PathBuf {
    packages(root)
        .join("qualification")
        .join(env!("CARGO_PKG_VERSION"))
}
