use anyhow::Result;
use rl_maps::MapCache;
use rl_protocol::*;
use rl_transport::*;
pub async fn endpoint(seed: u8) -> Result<iroh::Endpoint> {
    Ok(iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
        .crypto_provider(std::sync::Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .secret_key(iroh::SecretKey::from_bytes(&[seed; 32]))
        .alpns(vec![b"rllan/room/1".to_vec()])
        .relay_mode(iroh::RelayMode::Disabled)
        .bind_addr("127.0.0.1:0")?
        .bind()
        .await?)
}
pub async fn fixture() -> Result<(tempfile::TempDir, MapCache, MapManifest, SessionHandle)> {
    let dir = tempfile::tempdir()?;
    let cache = MapCache::new(dir.path().join("host"))?;
    let source = dir.path().join("network-fixture.udk");
    std::fs::write(&source, vec![37; 256 * 1024])?;
    let map = cache.import(&source, None)?;
    let endpoint = endpoint(1).await?;
    let state = RoomState {
        id: uuid::Uuid::new_v4().to_string(),
        name: "Contract test".into(),
        host: String::new(),
        members: vec![Member {
            endpoint: String::new(),
            slot: 0,
            name: "Host".into(),
            ready: false,
        }],
        map: Some(map.clone()),
        settings: GameSettings::default(),
        revision: 1,
    };
    let host = host_session(endpoint, cache.clone(), state, None).await?;
    Ok((dir, cache, map, host))
}
