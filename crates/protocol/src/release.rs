use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
pub const PRODUCT: &str = "rl-lan-companion";
pub const RELEASE_COMPONENTS: &[&str] = &[
    "rl-desktop.exe",
    "rl-engine.exe",
    "rl-cli.exe",
    "rl-launcher.exe",
    "rl-broker.exe",
    "rl-setup.exe",
];
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseFile {
    pub name: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseManifest {
    pub product: String,
    pub platform: String,
    pub version: String,
    pub sequence: u64,
    pub expires_at: u64,
    pub protocol: u16,
    pub files: Vec<ReleaseFile>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignedRelease {
    pub payload: String,
    pub signature: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivationState {
    pub active: String,
    pub previous: Option<String>,
    pub highest_sequence: u64,
    pub pending_health: bool,
}
#[derive(Clone, Debug)]
pub struct Publisher {
    pub public_key: [u8; 32],
    pub feed_url: Option<String>,
}
pub fn configured_publisher() -> Result<Option<Publisher>> {
    publisher_configuration(
        option_env!("RLLAN_PUBLISHER_KEY"),
        option_env!("RLLAN_UPDATE_URL"),
    )
}
fn publisher_configuration(key: Option<&str>, feed: Option<&str>) -> Result<Option<Publisher>> {
    match (key, feed) {
        (Some(key), feed) => {
            let public_key = hex::decode(key)?
                .try_into()
                .map_err(|_| anyhow::anyhow!("Publisher key must be 32 bytes"))?;
            if let Some(url) = feed {
                https_url(url)?;
            }
            Ok(Some(Publisher {
                public_key,
                feed_url: feed.map(str::to_owned),
            }))
        }
        (None, None) => Ok(None),
        _ => anyhow::bail!("A publisher feed requires a publisher key"),
    }
}
pub fn verify_release(
    envelope: &SignedRelease,
    key: &[u8; 32],
    now: u64,
    highest_sequence: u64,
) -> Result<ReleaseManifest> {
    ensure!(
        envelope.payload.len() <= 256 * 1024,
        "Release metadata too large"
    );
    VerifyingKey::from_bytes(key)?.verify(
        envelope.payload.as_bytes(),
        &Signature::from_slice(&STANDARD.decode(&envelope.signature)?)?,
    )?;
    let m: ReleaseManifest = serde_json::from_str(&envelope.payload)?;
    ensure!(
        m.product == PRODUCT && m.platform == "windows-x86_64" && m.protocol == 1,
        "Release product, platform or protocol mismatch"
    );
    let version = semver::Version::parse(&m.version)?;
    ensure!(
        m.version.len() <= 40 && version.pre.is_empty() && version.build.is_empty(),
        "Stable release version required"
    );
    ensure!(
        m.sequence > highest_sequence && m.expires_at > now,
        "Expired or replayed release"
    );
    ensure!(
        m.files.len() == RELEASE_COMPONENTS.len(),
        "Release must contain every application component"
    );
    let mut seen = std::collections::HashSet::new();
    for f in &m.files {
        ensure!(
            RELEASE_COMPONENTS.contains(&f.name.as_str()) && seen.insert(&f.name),
            "Unexpected or duplicate component"
        );
        ensure!(
            f.size > 0 && f.size <= 512 * 1024 * 1024,
            "Invalid component size"
        );
        ensure!(
            f.sha256.len() == 64 && hex::decode(&f.sha256)?.len() == 32,
            "Invalid component hash"
        );
        if let Some(url) = &f.url {
            https_url(url)?;
        }
    }
    Ok(m)
}
fn https_url(url: &str) -> Result<()> {
    let url = url::Url::parse(url)?;
    ensure!(
        url.scheme() == "https" && url.username().is_empty() && url.password().is_none(),
        "Publisher URLs must use HTTPS without credentials"
    );
    Ok(())
}

impl ReleaseManifest {
    pub fn require_online_components(&self) -> Result<()> {
        ensure!(
            self.files.iter().all(|file| file.url.is_some()),
            "Online release must provide every component URL"
        );
        Ok(())
    }

    pub fn require_upgrade_from(&self, active: &str) -> Result<()> {
        ensure!(
            semver::Version::parse(&self.version)? > semver::Version::parse(active)?,
            "Release version must be newer than the active version"
        );
        Ok(())
    }
}
#[cfg(test)]
mod tests;
