use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{path::Path, process::Command};
pub fn inventory(root: &Path) -> Result<()> {
    let result = Command::new("cargo")
        .args(["metadata", "--locked", "--format-version=1"])
        .current_dir(root)
        .output()?;
    ensure!(
        result.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    let packages:Vec<_>=value["packages"].as_array().ok_or_else(||anyhow::anyhow!("Missing package inventory"))?.iter().map(|p|serde_json::json!({"name":p["name"],"version":p["version"],"license":p["license"],"repository":p["repository"]})).collect();
    let products = crate::build_paths::packages(root);
    rl_maps::atomic_json(&products.join("dependencies.json"), &packages)
}
pub fn candidate(root: &Path) -> Result<()> {
    let qualification = crate::build_paths::qualification(root);
    std::fs::create_dir_all(&qualification)?;
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(qualification.join("candidate.lock"))?;
    lock.try_lock()
        .context("A qualification candidate is already being built")?;
    let stage = tempfile::Builder::new()
        .prefix(".candidate-")
        .tempdir_in(&qualification)?;
    let output = stage.path();
    let release = crate::build_paths::target(root)?.join("release");
    let names = [
        "rl-desktop.exe",
        "rl-engine.exe",
        "rl-cli.exe",
        "rl-preview.exe",
        "rl-launcher.exe",
        "rl-broker.exe",
        "rl-setup.exe",
        "rl-server.exe",
    ];
    let mut files = vec![];
    for name in names {
        let source = release.join(name);
        ensure!(
            source.is_file(),
            "Build release binaries first: cargo build --workspace --release"
        );
        let destination = output.join(name);
        std::fs::copy(source, &destination)?;
        let bytes = std::fs::read(&destination)?;
        files.push(serde_json::json!({"name":name,"size":bytes.len(),"sha256":hex::encode(Sha256::digest(&bytes))}));
    }
    let symbols = crate::build_paths::packages(root)
        .join("symbols")
        .join(env!("CARGO_PKG_VERSION"));
    std::fs::create_dir_all(&symbols)?;
    for entry in std::fs::read_dir(&release)? {
        let file = entry?;
        if file.path().extension().is_some_and(|e| e == "pdb") {
            std::fs::copy(file.path(), symbols.join(file.file_name()))?;
        }
    }
    for name in [
        "README.md",
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "THIRD-PARTY-NOTICES.md",
    ] {
        std::fs::copy(root.join(name), output.join(name))?;
    }
    std::fs::write(
        output.join("candidate.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"public_release":false,"qualification":"Pending real-game, clean-machine, signing, driver bundle and performance evidence","files":files}),
        )?,
    )?;
    crate::notices::guides(root, output)?;
    crate::notices::collect(root, output)?;
    let inventory: serde_json::Value =
        serde_json::from_reader(std::fs::File::open(output.join("dependencies.json"))?)?;
    rl_maps::atomic_json(
        &crate::build_paths::packages(root).join("dependencies.json"),
        &inventory,
    )?;
    let destination = qualification.join("candidate");
    if !destination.try_exists()? {
        return Ok(std::fs::rename(output, destination)?);
    }
    rl_maps::reject_reparse(&destination)?;
    let backup = tempfile::Builder::new()
        .prefix(".previous-candidate-")
        .tempdir_in(&qualification)?;
    let previous = backup.path().join("candidate");
    std::fs::rename(&destination, &previous)?;
    if let Err(error) = std::fs::rename(output, &destination) {
        if let Err(restore) = std::fs::rename(&previous, &destination) {
            anyhow::bail!(
                "Candidate replacement failed ({error}). Restoring the previous candidate failed ({restore}). Its files are at {}",
                backup.keep().display()
            );
        }
        return Err(error.into());
    }
    Ok(())
}
