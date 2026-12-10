use anyhow::Result;
use rl_maps::MapCache;
use rl_protocol::*;
use rl_transport::SessionHandle;
use std::path::PathBuf;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
pub(crate) struct Engine {
    pub root: PathBuf,
    pub config: crate::configuration::Configuration,
    pub presence: watch::Sender<Option<crate::discord::Presence>>,
    pub seed: [u8; 32],
    pub transfer_cancel: watch::Sender<u64>,
    pub community_client: reqwest::Client,
    pub cache: MapCache,
    pub snapshot: AppSnapshot,
    pub preferences: crate::preferences::Preferences,
    pub session: Option<SessionHandle>,
    pub bridge: Option<CancellationToken>,
    pub updates: watch::Sender<AppSnapshot>,
    pub client: reqwest::Client,
    pub public_host: bool,
    pub server: Option<ServerInfo>,
}
impl Engine {
    pub(crate) async fn open(root: PathBuf) -> Result<Self> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let seed = rl_platform::load_seed(&root.join("identity.dpapi"))?;
        let cache = MapCache::new(root.join("cache"))?;
        let config = crate::configuration::Configuration::open(&root)?;
        let preferences = config.prefs();
        let identity = ed25519_dalek::SigningKey::from_bytes(&seed)
            .verifying_key()
            .to_bytes();
        let initial = AppSnapshot {
            status: "Detecting Rocket League installations…".into(),
            identity: hex::encode(identity),
            ..Default::default()
        };
        let (updates, _) = watch::channel(initial.clone());
        let (transfer_cancel, _) = watch::channel(0u64);
        let cached_server = preferences.server_info.clone().filter(|s| {
            s.version == PROTOCOL_VERSION
                && s.relay_url
                    .as_deref()
                    .is_none_or(|u| url::Url::parse(u).is_ok_and(|u| u.scheme() == "https"))
        });
        let mut engine = Engine {
            root,
            config,
            presence: crate::discord::start(),
            seed,
            transfer_cancel,
            community_client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            cache,
            snapshot: initial,
            preferences,
            session: None,
            bridge: None,
            updates,
            client: reqwest::Client::builder()
                .https_only(true)
                .connect_timeout(std::time::Duration::from_secs(10))
                .read_timeout(std::time::Duration::from_secs(20))
                .redirect(reqwest::redirect::Policy::limited(5))
                .build()?,
            public_host: false,
            server: cached_server,
        };
        let _ = std::fs::remove_file(engine.root.join("session.active"));
        engine.snapshot.server_url = engine.preferences.server_url.clone();
        engine.snapshot.discord_enabled = engine.preferences.discord;
        engine.reconcile_config();
        engine.discover().await?;
        engine.reload_maps()?;
        engine.publish();
        Ok(engine)
    }
}
impl Engine {
    pub fn publish(&mut self) {
        self.snapshot.revision += 1;
        self.updates.send_replace(self.snapshot.clone());
    }
    pub fn reload_maps(&mut self) -> Result<()> {
        self.snapshot.maps = self
            .cache
            .list()?
            .iter()
            .map(|m| {
                let mut s = MapSummary::from(m);
                s.favorite = self.preferences.favorites.contains(&m.id);
                s.recent = self.preferences.recent_maps.contains(&m.id);
                s
            })
            .collect();
        Ok(())
    }
    pub async fn discover(&mut self) -> Result<()> {
        self.snapshot.installs =
            tokio::task::spawn_blocking(rl_platform::discover_installs).await?;
        self.snapshot.selected_install = self
            .preferences
            .selected_game
            .as_ref()
            .and_then(|p| self.snapshot.installs.iter().find(|i| i.root == *p))
            .cloned()
            .or_else(|| self.snapshot.installs.first().cloned());
        self.restore_selection().await?;
        let root = self.root.clone();
        let status = tokio::task::spawn_blocking(move || {
            rl_platform::check_broker_profile(&root)?;
            rl_platform::broker_request(rl_platform::BrokerRequest::Status)
        })
        .await?;
        self.snapshot.broker_available = status.is_ok();
        self.snapshot.driver_available = status.map(|r| r.driver_available).unwrap_or(false);
        self.snapshot.status = "Ready. Select a map to host, or paste an invitation.".into();
        Ok(())
    }
}
