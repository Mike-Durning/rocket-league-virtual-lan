use crate::PROTOCOL_VERSION;
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomInvite {
    pub version: u16,
    pub room_id: String,
    pub endpoint: String,
    pub secret: String,
    pub addresses: Vec<SocketAddr>,
    pub relay_url: Option<String>,
    pub community_url: Option<String>,
}
impl RoomInvite {
    pub fn encode(&self) -> Result<String> {
        self.validate()?;
        Ok(format!(
            "rllan://join/{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(self)?)
        ))
    }
    pub fn decode(value: &str) -> Result<Self> {
        let encoded = value
            .trim()
            .strip_prefix("rllan://join/")
            .unwrap_or(value.trim());
        ensure!(encoded.len() <= 8192, "Invite is too large");
        let invite: Self = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(encoded)?)?;
        invite.validate()?;
        Ok(invite)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == PROTOCOL_VERSION,
            "Incompatible invite protocol; update both applications"
        );
        ensure!(
            uuid::Uuid::parse_str(&self.room_id).is_ok(),
            "Invalid room ID"
        );
        ensure!(
            self.endpoint.len() == 64 && hex::decode(&self.endpoint)?.len() == 32,
            "Invalid endpoint identity"
        );
        ensure!(
            self.secret.len() == 64 && hex::decode(&self.secret)?.len() == 32,
            "Invalid invite secret"
        );
        ensure!(self.addresses.len() <= 16, "Too many endpoint addresses");
        for raw in [&self.relay_url, &self.community_url].into_iter().flatten() {
            let u = url::Url::parse(raw)?;
            ensure!(
                u.scheme() == "https" && u.username().is_empty() && u.password().is_none(),
                "Server URLs must use HTTPS without credentials"
            );
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invitation_round_trip_and_version_gate() {
        let mut i = RoomInvite {
            version: 1,
            room_id: uuid::Uuid::new_v4().to_string(),
            endpoint: "a".repeat(64),
            secret: "b".repeat(64),
            addresses: vec![],
            relay_url: None,
            community_url: None,
        };
        assert_eq!(
            RoomInvite::decode(&i.encode().unwrap()).unwrap().secret,
            i.secret
        );
        i.version = 2;
        assert!(i.encode().is_err());
    }
}
