use crate::{Community, state::now};
use anyhow::{Result, ensure};
use axum::http::HeaderMap;
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use rl_protocol::{Challenge, auth_payload};
pub(crate) fn challenge(state: &Community, identity: &str) -> Result<Challenge> {
    ensure!(
        identity.len() == 64 && hex::decode(identity)?.len() == 32,
        "Invalid identity"
    );
    let mut table = state
        .challenges
        .lock()
        .map_err(|_| anyhow::anyhow!("Challenge lock poisoned"))?;
    let time = now();
    table.retain(|_, (_, expiry)| *expiry >= time);
    ensure!(table.len() < 10_000, "Too many pending authentications");
    let nonce = hex::encode(rand::random::<[u8; 32]>());
    let expires_at = time + 30;
    table.insert(nonce.clone(), (identity.into(), expires_at));
    Ok(Challenge { nonce, expires_at })
}
pub(crate) fn authorize(
    state: &Community,
    headers: &HeaderMap,
    method: &str,
    path: &str,
    body: &[u8],
) -> Result<String> {
    let get = |name: &str| -> Result<String> {
        Ok(headers
            .get(name)
            .ok_or_else(|| anyhow::anyhow!("Missing authentication header"))?
            .to_str()?
            .to_string())
    };
    let identity = get("x-rl-identity")?;
    let nonce = get("x-rl-nonce")?;
    let signature = get("x-rl-signature")?;
    let entry = state
        .challenges
        .lock()
        .map_err(|_| anyhow::anyhow!("Challenge lock poisoned"))?
        .remove(&nonce)
        .ok_or_else(|| anyhow::anyhow!("Challenge expired or replayed"))?;
    ensure!(
        entry.0 == identity && entry.1 >= now(),
        "Challenge expired or wrong identity"
    );
    let public: [u8; 32] = hex::decode(&identity)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid identity"))?;
    VerifyingKey::from_bytes(&public)?.verify(
        &auth_payload(method, path, &nonce, body),
        &Signature::from_slice(&STANDARD.decode(signature)?)?,
    )?;
    ensure!(
        !state
            .store
            .get::<bool>(&format!("ban:{identity}"))?
            .unwrap_or(false),
        "Identity is banned"
    );
    Ok(identity)
}
#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn authorization_is_bound_to_body_and_single_use() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = crate::ServerConfig {
            name: "test".into(),
            bind: "127.0.0.1:0".parse().unwrap(),
            public_url: "http://127.0.0.1".into(),
            database: dir.path().join("db"),
            tls_cert: None,
            tls_key: None,
            relay_url: None,
            relay_bind: None,
            relay_tls_bind: None,
            relay_quic_bind: None,
            administrators: vec![],
            catalog: vec![],
            discord_client_id: None,
            discord_client_secret: None,
        };
        let state = Community::new(cfg).unwrap();
        let key = SigningKey::from_bytes(&[7; 32]);
        let id = hex::encode(key.verifying_key().to_bytes());
        let c = challenge(&state, &id).unwrap();
        let body = b"{}";
        let mut h = HeaderMap::new();
        h.insert("x-rl-identity", id.parse().unwrap());
        h.insert("x-rl-nonce", c.nonce.parse().unwrap());
        h.insert(
            "x-rl-signature",
            STANDARD
                .encode(
                    key.sign(&auth_payload("POST", "/v1/profile", &c.nonce, body))
                        .to_bytes(),
                )
                .parse()
                .unwrap(),
        );
        assert_eq!(
            authorize(&state, &h, "POST", "/v1/profile", body).unwrap(),
            id
        );
        assert!(authorize(&state, &h, "POST", "/v1/profile", body).is_err());
    }
}
