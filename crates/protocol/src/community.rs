use crate::{RoomInvite, RoomVisibility};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub version: u16,
    pub relay_url: Option<String>,
    pub discord_client_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomListing {
    pub id: String,
    pub owner: String,
    pub name: String,
    pub map_name: String,
    pub players: usize,
    pub visibility: RoomVisibility,
    pub invite: RoomInvite,
    pub updated_at: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Profile {
    pub identity: String,
    pub name: String,
    pub discord_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FriendAction {
    pub identity: String,
    pub action: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FriendRecord {
    pub identity: String,
    pub status: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Challenge {
    pub nonce: String,
    pub expires_at: u64,
}
#[derive(schemars::JsonSchema, Clone, Debug, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub download_url: String,
    pub source_url: String,
    pub preview_url: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModerationAction {
    pub identity: String,
    pub banned: bool,
}
pub fn auth_payload(method: &str, path: &str, nonce: &str, body: &[u8]) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    format!(
        "rllan-auth-v1\n{method}\n{path}\n{nonce}\n{}",
        hex::encode(Sha256::digest(body))
    )
    .into_bytes()
}
