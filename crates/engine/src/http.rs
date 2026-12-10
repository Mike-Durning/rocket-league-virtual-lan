use anyhow::{Result, ensure};
use serde::de::DeserializeOwned;
pub(crate) async fn json<T: DeserializeOwned>(response: reqwest::Response) -> Result<T> {
    let mut response = response.error_for_status()?;
    const LIMIT: usize = 8 * 1024 * 1024;
    ensure!(
        response.content_length().is_none_or(|v| v <= LIMIT as u64),
        "Community response exceeds 8 MiB limit"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= LIMIT,
            "Community response exceeds 8 MiB limit"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&bytes)?)
}
