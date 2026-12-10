use anyhow::{Result, ensure};
use rl_protocol::CatalogEntry;
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, path::PathBuf};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServerConfig {
    pub name: String,
    pub bind: SocketAddr,
    pub public_url: String,
    pub database: PathBuf,
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
    pub relay_url: Option<String>,
    pub relay_bind: Option<SocketAddr>,
    pub relay_tls_bind: Option<SocketAddr>,
    pub relay_quic_bind: Option<SocketAddr>,
    #[serde(default)]
    pub administrators: Vec<String>,
    #[serde(default)]
    pub catalog: Vec<CatalogEntry>,
    pub discord_client_id: Option<String>,
    pub discord_client_secret: Option<String>,
}
impl ServerConfig {
    pub fn read(path: &std::path::Path) -> Result<Self> {
        let s: Self = toml::from_str(&std::fs::read_to_string(path)?)?;
        s.validate()?;
        Ok(s)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.is_empty() && self.name.len() <= 120,
            "Invalid server name"
        );
        let url = url::Url::parse(&self.public_url)?;
        ensure!(
            url.scheme() == "https" || (url.scheme() == "http" && self.bind.ip().is_loopback()),
            "Public communities require HTTPS"
        );
        ensure!(
            self.bind.ip().is_loopback() || (self.tls_cert.is_some() && self.tls_key.is_some()),
            "Non-loopback directory requires TLS certificate and key"
        );
        if let Some(bind) = self.relay_quic_bind {
            ensure!(
                bind.port() == 7842
                    && self.relay_bind.is_some()
                    && self.relay_tls_bind.is_some()
                    && self.tls_cert.is_some()
                    && self.tls_key.is_some(),
                "QUIC address discovery requires a TLS relay and UDP port 7842 (the client default)"
            );
        }
        ensure!(self.catalog.len() <= 10_000, "Catalog too large");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_discovery_requires_tls_and_the_advertised_default_port() {
        let mut config: ServerConfig =
            toml::from_str(include_str!("../../../config/community.example.toml")).unwrap();
        config.relay_quic_bind = Some("127.0.0.1:7842".parse().unwrap());
        assert!(config.validate().is_err());
        config.relay_bind = Some("127.0.0.1:8081".parse().unwrap());
        config.relay_tls_bind = Some("127.0.0.1:8444".parse().unwrap());
        config.tls_cert = Some("cert.pem".into());
        config.tls_key = Some("key.pem".into());
        assert!(config.validate().is_ok());
        config.relay_quic_bind = Some("127.0.0.1:9999".parse().unwrap());
        assert!(config.validate().is_err());
    }
}
