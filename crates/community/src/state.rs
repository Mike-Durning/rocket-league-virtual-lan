use crate::{config::ServerConfig, store::Store};
use anyhow::Result;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
pub struct PendingOauth {
    pub identity: String,
    pub expires: u64,
}
pub struct Community {
    pub(crate) requests: std::sync::Arc<tokio::sync::Semaphore>,
    pub(crate) config: ServerConfig,
    pub(crate) store: Store,
    pub(crate) challenges: Mutex<HashMap<String, (String, u64)>>,
    pub(crate) oauth: Mutex<HashMap<String, PendingOauth>>,
    pub(crate) client: reqwest::Client,
}
impl Community {
    pub fn new(config: ServerConfig) -> Result<Arc<Self>> {
        config.validate()?;
        let store = Store::open(&config.database)?;
        Ok(Arc::new(Self {
            requests: std::sync::Arc::new(tokio::sync::Semaphore::new(64)),
            config,
            store,
            challenges: Mutex::new(HashMap::new()),
            oauth: Mutex::new(HashMap::new()),
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()?,
        }))
    }
}
pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub(crate) type ApiError = (axum::http::StatusCode, String);
pub(crate) fn fail(e: impl std::fmt::Display) -> ApiError {
    tracing::warn!(error=%e,"Community operation rejected");
    (
        axum::http::StatusCode::BAD_REQUEST,
        "Request rejected; inspect the community server log".into(),
    )
}
