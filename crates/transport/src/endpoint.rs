use anyhow::Result;
use iroh::{Endpoint, RelayMode, SecretKey, endpoint::presets};
use rl_protocol::{PROTOCOL_VERSION, RoomInvite};
pub(crate) const ALPN: &[u8] = b"rllan/room/1";
pub async fn create_endpoint(seed: [u8; 32], relay: Option<&str>) -> Result<Endpoint> {
    let mode = match relay {
        Some(url) => RelayMode::custom([url.parse()?]),
        None => RelayMode::Disabled,
    };
    Ok(Endpoint::builder(presets::Minimal)
        .crypto_provider(std::sync::Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .secret_key(SecretKey::from_bytes(&seed))
        .alpns(vec![ALPN.to_vec()])
        .relay_mode(mode)
        .bind()
        .await?)
}
pub fn make_invite(endpoint: &Endpoint, room_id: String, relay: Option<String>) -> RoomInvite {
    let secret: [u8; 32] = rand::random();
    RoomInvite {
        version: PROTOCOL_VERSION,
        room_id,
        endpoint: endpoint.id().to_string(),
        secret: hex::encode(secret),
        addresses: endpoint.addr().ip_addrs().copied().take(16).collect(),
        relay_url: relay,
        community_url: None,
    }
}
pub(crate) fn constant_secret(a: &str, b: &str) -> bool {
    use sha2::{Digest, Sha256};
    let a = Sha256::digest(a.as_bytes());
    let b = Sha256::digest(b.as_bytes());
    a.iter().zip(b.iter()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}
