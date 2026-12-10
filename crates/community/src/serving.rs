use crate::{Community, ServerConfig};
use anyhow::{Result, ensure};
pub async fn serve(config: ServerConfig) -> Result<()> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    config.validate()?;
    let state = Community::new(config.clone())?;
    let app = crate::router(state);
    let relay = if let Some(bind) = config.relay_bind {
        use iroh_relay::server::{
            CertConfig, RelayConfig, Server, ServerConfig as RelayServerConfig, TlsConfig,
        };
        let mut relay = RelayConfig::new(bind);
        if let Some(tls_bind) = config.relay_tls_bind {
            let cert = config
                .tls_cert
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Relay TLS certificate missing"))?;
            let key = config
                .tls_key
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Relay TLS key missing"))?;
            let rustls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key).await?;
            relay.tls = Some(TlsConfig::new(
                tls_bind,
                CertConfig::Manual {
                    server_config: (*rustls.get_inner()).clone(),
                },
            ));
        } else {
            ensure!(
                bind.ip().is_loopback(),
                "A public relay must have TLS configured"
            );
        }
        let mut cfg = RelayServerConfig::default();
        cfg.relay = Some(relay);
        cfg.quic = config
            .relay_quic_bind
            .map(iroh_relay::server::QuicConfig::new);
        Some(Server::spawn(cfg).await?)
    } else {
        None
    };
    tracing::info!(address=%config.bind,"Community directory starting");
    let result = if let (Some(cert), Some(key)) = (&config.tls_cert, &config.tls_key) {
        let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key).await?;
        axum_server::bind_rustls(config.bind, tls)
            .serve(app.into_make_service())
            .await
            .map_err(anyhow::Error::from)
    } else {
        let listener = tokio::net::TcpListener::bind(config.bind).await?;
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
            .map_err(anyhow::Error::from)
    };
    drop(relay);
    result
}
