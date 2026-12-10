use crate::{MapManifest, PROTOCOL_VERSION};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum RoomVisibility {
    Private,
    Public,
}
#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize)]
pub struct GameSettings {
    pub mode: String,
    pub team_size: u8,
    pub mutators: String,
}
impl Default for GameSettings {
    fn default() -> Self {
        Self {
            mode: "Soccar".into(),
            team_size: 3,
            mutators: "Unlimited boost (optional)".into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Member {
    pub endpoint: String,
    pub slot: u8,
    pub name: String,
    pub ready: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomState {
    pub id: String,
    pub name: String,
    pub host: String,
    pub members: Vec<Member>,
    pub map: Option<MapManifest>,
    pub settings: GameSettings,
    pub revision: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PeerHello {
    pub version: u16,
    pub room_id: String,
    pub secret: String,
    pub name: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum PeerControl {
    Hello(PeerHello),
    Welcome(RoomState),
    State(RoomState),
    Ready(bool),
    RequestAsset { map_id: String, path: String },
    AssetHeader { size: u64, sha256: String },
    Rejected(String),
    Ping(u64),
    Pong(u64),
    Leave,
}
impl PeerHello {
    pub fn version_supported(&self) -> bool {
        self.version == PROTOCOL_VERSION
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NetworkStats {
    pub direct: bool,
    pub latency_ms: f64,
    pub packet_loss_percent: f64,
    pub sent_frames: u64,
    pub received_frames: u64,
    pub dropped_frames: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
}

impl RoomState {
    pub fn validate(&self) -> anyhow::Result<()> {
        use anyhow::ensure;
        ensure!(
            uuid::Uuid::parse_str(&self.id).is_ok()
                && !self.name.is_empty()
                && self.name.len() <= 120,
            "Invalid room identity"
        );
        ensure!(
            !self.members.is_empty() && self.members.len() <= crate::MAX_PLAYERS,
            "Invalid room member count"
        );
        let mut ids = std::collections::HashSet::new();
        let mut slots = std::collections::HashSet::new();
        for m in &self.members {
            ensure!(
                m.slot < 8 && slots.insert(m.slot) && ids.insert(&m.endpoint),
                "Invalid or duplicated member slot/identity"
            );
            ensure!(
                m.endpoint.len() == 64
                    && hex::decode(&m.endpoint)?.len() == 32
                    && !m.name.is_empty()
                    && m.name.len() <= 64,
                "Invalid member metadata"
            );
        }
        ensure!(
            self.members
                .iter()
                .any(|m| m.slot == 0 && m.endpoint == self.host),
            "Host must own slot zero"
        );
        ensure!(
            (1..=4).contains(&self.settings.team_size)
                && self.settings.mode.len() <= 64
                && self.settings.mutators.len() <= 512,
            "Invalid game settings"
        );
        if let Some(map) = &self.map {
            map.validate()?;
        }
        Ok(())
    }
}
