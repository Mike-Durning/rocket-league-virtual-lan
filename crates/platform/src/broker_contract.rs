use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum BrokerRequest {
    Status,
    PrepareMap {
        game_root: String,
        map_id: String,
    },
    Restore,
    OpenAdapter {
        room_id: String,
        slot: u8,
        game_root: String,
    },
    CloseAdapter,
    ApplyUpdate {
        staging: String,
        release: rl_protocol::SignedRelease,
    },
    ConfirmHealthy {
        version: String,
    },
    Rollback,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrokerEnvelope {
    pub version: u16,
    pub request: BrokerRequest,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BrokerResponse {
    pub ok: bool,
    pub message: String,
    pub adapter_handle: Option<u64>,
    pub adapter_guid: Option<String>,
    pub driver_available: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrokerConfig {
    pub version: u16,
    pub owner_sid: String,
    pub user_data_root: String,
    pub install_root: String,
    pub adapter_guid: String,
}
pub const BROKER_PIPE: &str = r"\\.\pipe\RLLanCompanion.v1";
pub const SERVICE_NAME: &str = "RLLanCompanion";
pub fn broker_request(request: BrokerRequest) -> anyhow::Result<BrokerResponse> {
    #[cfg(windows)]
    {
        crate::windows::broker_client::request(request)
    }
    #[cfg(not(windows))]
    {
        let _ = request;
        anyhow::bail!("The Windows broker is unavailable on this platform")
    }
}

/// Only the profile selected during explicit machine integration may prepare game files.
pub fn check_broker_profile(root: &std::path::Path) -> anyhow::Result<()> {
    let config: BrokerConfig = serde_json::from_reader(
        std::fs::File::open(crate::machine_root().join("broker.json")).map_err(|_| {
            anyhow::anyhow!("Install game integration for this profile to prepare the virtual LAN")
        })?,
    )?;
    anyhow::ensure!(
        std::path::Path::new(&config.user_data_root).canonicalize()? == root.canonicalize()?,
        "The installed game integration belongs to a different profile"
    );
    Ok(())
}
