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
    pub url: String,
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
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ActivationState {
    pub active: String,
    pub previous: Option<String>,
    pub highest_sequence: u64,
    pub pending_health: bool,
}
#[derive(Clone, Debug)]
pub struct Publisher {
    pub public_key: [u8; 32],
    pub feed_url: String,
}
pub fn configured_publisher() -> Result<Option<Publisher>> {
    match (
        option_env!("RLLAN_PUBLISHER_KEY"),
        option_env!("RLLAN_UPDATE_URL"),
    ) {
        (Some(key), Some(url)) => {
            let public_key = hex::decode(key)?
                .try_into()
                .map_err(|_| anyhow::anyhow!("Publisher key must be 32 bytes"))?;
            ensure!(
                url::Url::parse(url)?.scheme() == "https",
                "Publisher feed requires HTTPS"
            );
            Ok(Some(Publisher {
                public_key,
                feed_url: url.into(),
            }))
        }
        (None, None) => Ok(None),
        _ => anyhow::bail!("Publisher key and feed URL must be configured together"),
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
        version.pre.is_empty() && version.build.is_empty(),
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
        let u = url::Url::parse(&f.url)?;
        ensure!(
            u.scheme() == "https" && u.username().is_empty() && u.password().is_none(),
            "Component URL must use HTTPS without credentials"
        );
    }
    Ok(m)
}
#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    fn signed() -> (SignedRelease, [u8; 32]) {
        let key = SigningKey::from_bytes(&[3; 32]);
        let m = ReleaseManifest {
            product: PRODUCT.into(),
            platform: "windows-x86_64".into(),
            version: "1.0.0".into(),
            sequence: 7,
            expires_at: 500,
            protocol: 1,
            files: RELEASE_COMPONENTS
                .iter()
                .map(|n| ReleaseFile {
                    name: (*n).into(),
                    sha256: "a".repeat(64),
                    size: 100,
                    url: format!("https://example.org/{n}"),
                })
                .collect(),
        };
        let payload = serde_json::to_string(&m).unwrap();
        let signature = STANDARD.encode(key.sign(payload.as_bytes()).to_bytes());
        (
            SignedRelease { payload, signature },
            key.verifying_key().to_bytes(),
        )
    }
    #[test]
    fn requires_publisher_signature_and_freshness() {
        let (mut e, key) = signed();
        assert!(verify_release(&e, &key, 100, 6).is_ok());
        assert!(verify_release(&e, &key, 100, 7).is_err());
        assert!(verify_release(&e, &key, 501, 6).is_err());
        e.payload.push(' ');
        assert!(verify_release(&e, &key, 100, 6).is_err());
    }
}
