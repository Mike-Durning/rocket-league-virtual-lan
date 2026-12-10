use anyhow::{Result, ensure};
use iroh::{Endpoint, RelayMode, SecretKey, endpoint::presets};
use iroh_relay::{
    server::{CertConfig, RelayConfig, Server, ServerConfig, TlsConfig},
    tls::CaTlsConfig,
};
use rl_maps::MapCache;
use rl_protocol::*;
use rl_transport::*;
use std::{sync::Arc, time::Duration};
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn verified_room_and_assets_work_with_direct_paths_disabled() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(45), async {
        let (certificates, tls) = iroh_relay::server::testing::self_signed_tls_certs_and_config();
        let mut relay = RelayConfig::new("127.0.0.1:0".parse::<std::net::SocketAddr>()?);
        relay.tls = Some(TlsConfig::new(
            "127.0.0.1:0".parse::<std::net::SocketAddr>()?,
            CertConfig::Manual { server_config: tls },
        ));
        let mut config = ServerConfig::default();
        config.relay = Some(relay);
        config.quic = Some(iroh_relay::server::QuicConfig::new(
            "127.0.0.1:0".parse::<std::net::SocketAddr>()?,
        ));
        let server = Server::spawn(config).await?;
        let url = format!("https://{}", server.https_addr().unwrap());
        let endpoint = |seed: u8| {
            Endpoint::builder(presets::Minimal)
                .secret_key(SecretKey::from_bytes(&[seed; 32]))
                .crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
                .alpns(vec![b"rllan/room/1".to_vec()])
                .ca_tls_config(CaTlsConfig::custom_roots(certificates.clone()))
                .relay_mode(RelayMode::custom([url.parse().unwrap()]))
                .clear_ip_transports()
        };
        let host_endpoint = endpoint(10).bind().await?;
        let guest_endpoint = endpoint(11).bind().await?;
        host_endpoint.online().await;
        guest_endpoint.online().await;
        ensure!(
            host_endpoint.addr().ip_addrs().next().is_none()
                && guest_endpoint.addr().ip_addrs().next().is_none(),
            "Direct transports must be absent"
        );
        let dir = tempfile::tempdir()?;
        let cache = MapCache::new(dir.path().join("host"))?;
        let source = dir.path().join("fixture.udk");
        std::fs::write(&source, vec![27; 64 * 1024])?;
        let map = cache.import(&source, None)?;
        let state = RoomState {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Relay fixture".into(),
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
        let host = host_session(host_endpoint, cache, state, Some(url)).await?;
        let received = MapCache::new(dir.path().join("guest"))?;
        let mut guest = join_session(
            guest_endpoint,
            received.clone(),
            host.invite.clone(),
            "Guest".into(),
        )
        .await?;
        let mut synchronized = false;
        loop {
            match guest.events.recv().await {
                Some(SessionEvent::MapReady(m)) => {
                    ensure!(m.id == map.id, "Map mismatch");
                    received.verify(&m)?;
                    synchronized = true;
                }
                Some(SessionEvent::Stats(stats)) if synchronized => {
                    ensure!(!stats.direct, "Forced relay selected a direct path");
                    break;
                }
                Some(SessionEvent::Closed(e) | SessionEvent::Error(e)) => anyhow::bail!(e),
                Some(_) => {}
                None => anyhow::bail!("Room ended unexpectedly"),
            }
        }
        host.cancel.cancel();
        guest.cancel.cancel();
        drop(server);
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    Ok(())
}
