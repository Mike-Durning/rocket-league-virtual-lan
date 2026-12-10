use anyhow::{Context, Result, ensure};
use rl_protocol::*;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
pub async fn fetch_release(
    client: &reqwest::Client,
    publisher: &Publisher,
    highest: u64,
) -> Result<(SignedRelease, ReleaseManifest)> {
    let response = client
        .get(
            publisher
                .feed_url
                .as_deref()
                .context("No publisher feed configured")?,
        )
        .send()
        .await?
        .error_for_status()?;
    ensure!(
        response.content_length().is_none_or(|n| n <= 512 * 1024),
        "Release metadata too large"
    );
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= 512 * 1024,
            "Release metadata too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    let envelope: SignedRelease = serde_json::from_slice(&bytes)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let manifest = verify_release(&envelope, &publisher.public_key, now, highest)?;
    manifest.require_online_components()?;
    Ok((envelope, manifest))
}
pub async fn stage_release(
    client: &reqwest::Client,
    manifest: &ReleaseManifest,
    cache: &Path,
    installed: &Path,
) -> Result<PathBuf> {
    manifest.require_online_components()?;
    let stage = cache.join(&manifest.version);
    tokio::fs::create_dir_all(&stage).await?;
    for file in &manifest.files {
        let target = stage.join(&file.name);
        if valid(&target, file).await? {
            continue;
        }
        let existing = installed.join(&file.name);
        if valid(&existing, file).await? {
            tokio::fs::copy(existing, &target).await?;
            continue;
        }
        let part = stage.join(format!("{}.part", file.name));
        let url = file.url.as_deref().context("Missing component URL")?;
        let mut response = client.get(url).send().await?.error_for_status()?;
        let mut output = tokio::fs::File::create(&part).await?;
        let mut total = 0u64;
        while let Some(chunk) = response.chunk().await? {
            total = total
                .checked_add(chunk.len() as u64)
                .ok_or_else(|| anyhow::anyhow!("Download overflow"))?;
            ensure!(total <= file.size, "Update download exceeds signed size");
            output.write_all(&chunk).await?;
        }
        output.sync_all().await?;
        drop(output);
        ensure!(
            total == file.size && valid(&part, file).await?,
            "Downloaded component integrity check failed"
        );
        tokio::fs::rename(part, &target).await?;
    }
    Ok(stage)
}
async fn valid(path: &Path, file: &ReleaseFile) -> Result<bool> {
    let Ok(meta) = tokio::fs::metadata(path).await else {
        return Ok(false);
    };
    if meta.len() != file.size {
        return Ok(false);
    }
    let p = path.to_path_buf();
    let hash = tokio::task::spawn_blocking(move || rl_maps::hash_file(&p)).await??;
    Ok(hash == file.sha256)
}
