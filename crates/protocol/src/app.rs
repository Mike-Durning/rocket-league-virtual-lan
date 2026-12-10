use crate::{CatalogEntry, FriendRecord, MapManifest, NetworkStats, RoomListing, RoomState};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameInstall {
    pub root: String,
    pub launcher: String,
    pub build: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MapSummary {
    pub id: String,
    pub name: String,
    pub author: String,
    pub favorite: bool,
    pub recent: bool,
    pub bytes: u64,
}
impl From<&MapManifest> for MapSummary {
    fn from(m: &MapManifest) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            author: m.author.clone(),
            favorite: false,
            recent: false,
            bytes: m.files.iter().map(|f| f.size).sum(),
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub revision: u64,
    pub installs: Vec<GameInstall>,
    pub selected_install: Option<GameInstall>,
    pub maps: Vec<MapSummary>,
    pub room: Option<RoomState>,
    pub invite: Option<String>,
    pub network: NetworkStats,
    pub network_ready: bool,
    pub map_ready: bool,
    pub match_observed: bool,
    pub status: String,
    pub error: Option<String>,
    pub transfer_progress: Option<f32>,
    pub server_url: String,
    pub public_rooms: Vec<RoomListing>,
    pub catalog: Vec<CatalogEntry>,
    pub friends: Vec<FriendRecord>,
    pub identity: String,
    pub driver_available: bool,
    pub broker_available: bool,
    pub discord_enabled: bool,
    #[serde(default)]
    pub settings: crate::SettingsView,
    #[serde(default)]
    pub unread_jobs: usize,
}
