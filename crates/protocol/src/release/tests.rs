use super::*;
use ed25519_dalek::{Signer, SigningKey};
fn signed(online: bool) -> (SignedRelease, [u8; 32]) {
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
                url: online.then(|| format!("https://example.org/{n}")),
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
    let (mut e, key) = signed(true);
    assert!(verify_release(&e, &key, 100, 6).is_ok());
    assert!(verify_release(&e, &key, 100, 7).is_err());
    assert!(verify_release(&e, &key, 501, 6).is_err());
    e.payload.push(' ');
    assert!(verify_release(&e, &key, 100, 6).is_err());
}

#[test]
fn manual_release_omits_urls_and_online_requires_all_of_them() -> Result<()> {
    let (envelope, key) = signed(false);
    assert!(!envelope.payload.contains("\"url\""));
    let manual = verify_release(&envelope, &key, 100, 6)?;
    assert!(manual.require_online_components().is_err());
    assert!(manual.require_upgrade_from("0.99.0").is_ok());
    assert!(manual.require_upgrade_from("1.0.0").is_err());
    assert!(manual.require_upgrade_from("1.1.0").is_err());
    let (envelope, key) = signed(true);
    let mut online = verify_release(&envelope, &key, 100, 6)?;
    online.require_online_components()?;
    online.files.last_mut().unwrap().url = None;
    assert!(online.require_online_components().is_err());
    assert!(publisher_configuration(Some(&hex::encode(key)), None)?.is_some());
    assert!(publisher_configuration(None, Some("https://example.org")).is_err());
    Ok(())
}
