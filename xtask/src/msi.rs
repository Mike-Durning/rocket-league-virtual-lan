mod authoring;
use anyhow::{Context, Result, ensure};
use authoring::author;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const UPGRADE: &str = "02B7BEB7-E6E5-4C9F-90DF-731005243B1B";
const FIXTURE: &str = "71513EBD-365A-4E97-9DB3-A5F08C19DAA7";

pub(crate) fn build(root: &Path, args: &[String]) -> Result<()> {
    let flag = |name: &str| args.iter().any(|f| f == name);
    let argument = |name: &str| {
        args.windows(2)
            .find(|p| p[0] == name)
            .map(|p| p[1].as_str())
    };
    let fixture = flag("--fixture");
    let dev = flag("--development") || fixture;
    let qualification = flag("--qualification");
    ensure!(!dev || !qualification, "Select one MSI mode");
    let version = env!("CARGO_PKG_VERSION");
    let source = if let Some(path) = argument("--payload") {
        PathBuf::from(path)
    } else if dev {
        crate::build_paths::target(root)?.join("release")
    } else {
        let payload = if qualification {
            crate::build_paths::qualification(root)
        } else {
            crate::build_paths::distribution(root)
        }
        .join("payload");
        let previous_location = root.join("dist").join(format!("release-{version}"));
        if !qualification && !payload.exists() && previous_location.is_dir() {
            previous_location
        } else {
            payload
        }
    }
    .canonicalize()?;
    let mut files = BTreeMap::new();
    for &name in rl_protocol::RELEASE_COMPONENTS {
        files.insert(name.to_owned(), source.join(name));
    }
    let legal = if dev { root } else { &source };
    for name in ["LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY-NOTICES.md"] {
        files.insert(name.into(), legal.join(name));
    }
    if !dev {
        let envelope: rl_protocol::SignedRelease =
            serde_json::from_reader(fs::File::open(source.join("release.json"))?)?;
        let publisher = rl_protocol::configured_publisher()?
            .context("The release MSI requires the compiled publisher key")?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();
        let release = rl_protocol::verify_release(&envelope, &publisher.public_key, now, 0)?;
        ensure!(
            release.version == version,
            "Signed payload version mismatch"
        );
        for item in release.files {
            ensure!(
                rl_maps::hash_file(&source.join(item.name))? == item.sha256,
                "Signed payload changed"
            );
        }
        for name in ["release.json", "dependencies.json"] {
            files.insert(name.into(), source.join(name));
        }
        for name in ["driver", "driver-source", "dependency-licenses"] {
            tree(&source, &source.join(name), &mut files)?;
        }
    }
    ensure!(
        files.values().all(|p| p.is_file()),
        "A client or notice file is missing from the MSI inputs"
    );
    let output = if let Some(path) = argument("--output-dir") {
        std::path::absolute(path)?
    } else if dev || qualification {
        crate::build_paths::qualification(root).join("msi")
    } else {
        crate::build_paths::distribution(root).join("msi")
    };
    fs::create_dir_all(&output)?;
    let stage = tempfile::tempdir_in(&output)?;
    let components = stage.path().join("payload.wxs");
    fs::write(
        &components,
        author(&files, if fixture { FIXTURE } else { UPGRADE })?,
    )?;
    let (name, folder, scheme, family) = if fixture {
        (
            "RL LAN Companion Qualification",
            "RLLanCompanionQualification",
            "rllan-qualification",
            FIXTURE,
        )
    } else {
        ("RL LAN Companion", "RLLanCompanion", "rllan", UPGRADE)
    };
    let label = if fixture {
        "fixture"
    } else if dev {
        "development"
    } else if qualification {
        "qualification"
    } else {
        "release"
    };
    let path = output.join(format!("RL-LAN-Companion-{version}-x64-{label}.msi"));
    let wix = std::env::var_os("RLLAN_WIX").unwrap_or_else(|| "wix".into());
    let status = Command::new(wix)
        .args(["build", "-arch", "x64", "-d"])
        .arg(format!("ProductName={name}"))
        .arg("-d")
        .arg(format!("UpgradeCode={family}"))
        .arg("-d")
        .arg(format!("Version={version}"))
        .arg("-d")
        .arg(format!("InstallName={folder}"))
        .arg("-d")
        .arg(format!("Scheme={scheme}"))
        .arg("-intermediateFolder")
        .arg(stage.path())
        .arg("-o")
        .arg(&path)
        .arg(root.join("packaging/windows/Companion.wxs"))
        .arg(components)
        .status()
        .context("Install WiX v5 or set RLLAN_WIX")?;
    ensure!(status.success(), "WiX did not assemble the per-user MSI");
    use std::io::Write;
    writeln!(std::io::stdout().lock(), "{}", path.display())?;
    Ok(())
}

fn tree(source: &Path, dir: &Path, files: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    rl_maps::reject_reparse(dir)?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        rl_maps::reject_reparse(&path)?;
        if entry.file_type()?.is_dir() {
            tree(source, &path, files)?;
        } else {
            files.insert(
                path.strip_prefix(source)?
                    .to_str()
                    .context("Non-Unicode MSI path")?
                    .replace('\\', "/"),
                path,
            );
        }
    }
    Ok(())
}
