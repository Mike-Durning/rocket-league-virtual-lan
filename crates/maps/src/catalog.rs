use anyhow::{Result, ensure};
use rl_protocol::CatalogEntry;
use serde::Deserialize;
#[derive(Deserialize)]
struct Page {
    data: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    name: String,
    description_short: String,
    download_url: String,
    media: Vec<String>,
}
pub async fn lethamyr_catalog(client: &reqwest::Client) -> Result<Vec<CatalogEntry>> {
    let mut out = Vec::new();
    for page in 1..=8 {
        let response = client
            .get(format!("https://lethamyr.com/api/v1/maps?page={page}"))
            .timeout(std::time::Duration::from_secs(20))
            .send()
            .await?
            .error_for_status()?;
        let mut response = response;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= 4 * 1024 * 1024,
                "Catalog response too large"
            );
            bytes.extend_from_slice(&chunk);
        }

        let data: Page = serde_json::from_slice(&bytes)?;
        if data.data.is_empty() {
            break;
        }
        for entry in data.data {
            out.push(CatalogEntry {
                id: entry.download_url.clone(),
                name: entry.name,
                author: "Lethamyr".into(),
                description: entry.description_short,
                download_url: entry.download_url,
                source_url: "https://lethamyr.com/maps".into(),
                preview_url: entry.media.into_iter().next(),
            });
        }
    }
    Ok(out)
}
