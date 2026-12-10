mod driver_package;
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};
use rl_protocol::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};
#[derive(Deserialize)]
struct Inputs {
    base_url: Option<String>,
    sequence: u64,
    expires_at: u64,
    driver_bundle: PathBuf,
    driver_source: PathBuf,
}
const GATES: &[&str] = &[
    "steam_epic_matches",
    "eight_players",
    "forced_relay",
    "clean_install_repair_uninstall",
    "update_rollback",
    "crash_game_file_recovery",
    "performance_reference",
    "authenticode_signed",
    "driver_package_and_source",
];
fn qualify(path: &Path) -> Result<()> {
    let q: serde_json::Value = serde_json::from_slice(
        &std::fs::read(path).context("Supply qualification.json with recorded evidence")?,
    )?;
    for gate in GATES {
        ensure!(
            q[*gate]["passed"] == true,
            "Unqualified release gate: {gate}"
        );
        let evidence = q[*gate]["evidence"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .context("Evidence path is required")?;
        ensure!(
            path.parent()
                .unwrap_or(Path::new("."))
                .join(evidence)
                .is_file(),
            "Evidence file is missing: {evidence}"
        );
    }
    Ok(())
}

pub fn package(root: &Path, args: &[String]) -> Result<()> {
    let options = options::Options::parse(root, args)?;
    if !options.qualification {
        qualify(&options.evidence)?;
    }
    let inputs: Inputs = serde_json::from_slice(&std::fs::read(&options.inputs)?)?;
    let publisher = configured_publisher()?.context("Rebuild with RLLAN_PUBLISHER_KEY")?;
    let base = inputs
        .base_url
        .as_deref()
        .map(url::Url::parse)
        .transpose()?;
    ensure!(
        base.is_some() == publisher.feed_url.is_some(),
        "Set base_url and RLLAN_UPDATE_URL together for an online feed"
    );
    if let Some(base) = &base {
        ensure!(
            base.scheme() == "https"
                && base.username().is_empty()
                && base.password().is_none()
                && base.query().is_none()
                && base.fragment().is_none()
                && base.path().ends_with('/'),
            "Release base URL must be an HTTPS directory"
        );
    }
    let key_file = std::env::var_os("RLLAN_SIGNING_KEY_FILE")
        .context("Set RLLAN_SIGNING_KEY_FILE to a protected 32-byte hex seed file")?;
    let encoded = std::fs::read_to_string(key_file)?;
    let bytes: [u8; 32] = hex::decode(encoded.trim())?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Signing seed must be 32 bytes"))?;
    let key = SigningKey::from_bytes(&bytes);
    ensure!(
        key.verifying_key().to_bytes() == publisher.public_key,
        "Signing key does not match compiled publisher"
    );
    let version = env!("CARGO_PKG_VERSION");
    let destination = &options.output;
    let parent = destination
        .parent()
        .context("Payload output needs a parent directory")?;
    ensure!(
        !destination.exists(),
        "Release payload output already exists"
    );
    std::fs::create_dir_all(parent)?;
    let temporary = tempfile::Builder::new()
        .prefix("rllan-release-")
        .tempdir_in(parent)?;
    let mut files = Vec::new();
    let release = &options.signed_bin;
    for name in RELEASE_COMPONENTS {
        let file = temporary.path().join(name);
        rl_maps::synced_copy(&release.join(name), &file)?;
        verify_signature(&file)?;
        if [
            "rl-broker.exe",
            "rl-launcher.exe",
            "rl-setup.exe",
            "rl-desktop.exe",
        ]
        .contains(name)
        {
            let bytes = std::fs::read(&file)?;
            let expected = hex::encode(publisher.public_key);
            ensure!(
                bytes
                    .windows(expected.len())
                    .any(|v| v == expected.as_bytes()),
                "{name} does not embed the configured publisher key"
            );
            if let Some(feed) = &publisher.feed_url {
                ensure!(
                    bytes.windows(feed.len()).any(|v| v == feed.as_bytes()),
                    "{name} does not embed the configured feed"
                );
            }
        }
        files.push(ReleaseFile {
            name: (*name).into(),
            sha256: rl_maps::hash_file(&file)?,
            size: std::fs::metadata(&file)?.len(),
            url: base
                .as_ref()
                .map(|base| base.join(name).map(|url| url.to_string()))
                .transpose()?,
        });
    }
    let manifest = ReleaseManifest {
        product: PRODUCT.into(),
        platform: "windows-x86_64".into(),
        version: version.into(),
        sequence: inputs.sequence,
        expires_at: inputs.expires_at,
        protocol: PROTOCOL_VERSION,
        files,
    };
    let payload = serde_json::to_string(&manifest)?;
    let envelope = SignedRelease {
        signature: STANDARD.encode(key.sign(payload.as_bytes()).to_bytes()),
        payload,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    verify_release(&envelope, &publisher.public_key, now, 0)?;
    rl_maps::atomic_json(&temporary.path().join("release.json"), &envelope)?;
    for file in [
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "THIRD-PARTY-NOTICES.md",
        "README.md",
    ] {
        std::fs::copy(root.join(file), temporary.path().join(file))?;
    }
    if !options.qualification {
        std::fs::copy(
            &options.evidence,
            temporary.path().join("qualification.json"),
        )?;
    }
    crate::notices::guides(root, temporary.path())?;
    crate::notices::collect(root, temporary.path())?;
    driver_package::stage(
        &options.input_path(&inputs.driver_bundle),
        &options.input_path(&inputs.driver_source),
        temporary.path(),
    )?;
    std::fs::rename(temporary.path(), destination)?;
    Ok(())
}
mod options;
fn verify_signature(path: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        rl_platform::verify_authenticode(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        anyhow::bail!("Qualify Windows Authenticode signatures on Windows")
    }
}
