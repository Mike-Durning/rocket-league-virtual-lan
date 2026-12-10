use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    #[serde(default)]
    pub selected_launcher: Option<String>,
    pub selected_game: Option<String>,
    pub server_url: String,
    #[serde(default)]
    pub server_info: Option<rl_protocol::ServerInfo>,
    pub favorites: BTreeSet<String>,
    pub recent_maps: Vec<String>,
    pub discord: bool,
}

impl Preferences {
    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        use anyhow::ensure;
        ensure!(
            self.recent_maps.len() <= 32 && self.favorites.len() <= 512,
            "Invalid map preference count"
        );
        for id in self.recent_maps.iter().chain(&self.favorites) {
            ensure!(
                id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid stored map ID"
            );
        }
        if !self.server_url.is_empty() {
            let url = url::Url::parse(&self.server_url)?;
            ensure!(
                url.scheme() == "https"
                    || (url.scheme() == "http"
                        && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))),
                "Invalid community URL"
            );
            ensure!(
                url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none(),
                "Invalid community address"
            );
        }
        if let Some(server) = &self.server_info {
            ensure!(
                !self.server_url.is_empty() && server.version == rl_protocol::PROTOCOL_VERSION,
                "Invalid saved community"
            );
            if let Some(relay) = &server.relay_url {
                let relay = url::Url::parse(relay)?;
                ensure!(
                    relay.scheme() == "https"
                        && relay.username().is_empty()
                        && relay.password().is_none(),
                    "Invalid relay URL"
                );
            }
        }
        Ok(())
    }
}
