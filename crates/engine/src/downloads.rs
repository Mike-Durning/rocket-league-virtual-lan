use anyhow::{Result, ensure};
use rl_protocol::*;
use tokio::io::AsyncWriteExt;
pub(crate) async fn stage_download(
    client: &reqwest::Client,
    cache: rl_maps::MapCache,
    root: &std::path::Path,
    entry: CatalogEntry,
    mut cancelled: tokio::sync::watch::Receiver<u64>,
    generation: u64,
    progress: &tokio::sync::watch::Sender<Option<f32>>,
) -> Result<ImportDraft> {
    ensure!(*cancelled.borrow() == generation, "Transfer cancelled");
    let url = url::Url::parse(&entry.download_url)?;
    ensure!(
        url.scheme() == "https" && url.username().is_empty() && url.password().is_none(),
        "Map downloads require HTTPS without credentials"
    );
    progress.send_replace(Some(0.0));
    let downloads = root.join("downloads");
    tokio::fs::create_dir_all(&downloads).await?;
    let temporary = tempfile::tempdir_in(&downloads)?;
    let target = temporary.path().join("download.zip");
    let mut response = tokio::select! {_=cancelled.changed()=>anyhow::bail!("Transfer cancelled"),response=client.get(url).send()=>response?.error_for_status()?};
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    ensure!(
        !content_type.contains("text/html"),
        "Map provider returned a webpage instead of a file. Download it from the source and import it."
    );
    let expected = response.content_length();
    ensure!(
        expected.is_none_or(|n| n <= MAX_MAP_BYTES),
        "Map download is too large"
    );
    let mut output = tokio::fs::File::create(&target).await?;
    let mut received = 0u64;
    let mut last = std::time::Instant::now();
    loop {
        let chunk = tokio::select! {_=cancelled.changed()=>anyhow::bail!("Transfer cancelled"),chunk=response.chunk()=>chunk?};
        let Some(chunk) = chunk else {
            break;
        };
        received = received
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| anyhow::anyhow!("Download overflow"))?;
        ensure!(received <= MAX_MAP_BYTES, "Map download exceeds limit");
        output.write_all(&chunk).await?;
        if last.elapsed().as_millis() >= 250 {
            progress.send_replace(expected.map(|n| received as f32 / n.max(1) as f32));
            last = std::time::Instant::now();
        }
    }
    output.sync_all().await?;
    drop(output);
    let mut file = target.clone();
    let mut prefix = [0u8; 4];
    {
        use tokio::io::AsyncReadExt;
        tokio::fs::File::open(&target)
            .await?
            .read_exact(&mut prefix)
            .await?;
    }
    if prefix != [0x50, 0x4b, 0x03, 0x04] {
        ensure!(
            prefix == [0xc1, 0x83, 0x2a, 0x9e] || prefix == [0x9e, 0x2a, 0x83, 0xc1],
            "Provider response is not a ZIP or Unreal package"
        );
        file = temporary.path().join("download.udk");
        tokio::fs::rename(&target, &file).await?;
    }
    let draft = tokio::task::spawn_blocking(move || cache.stage_import(&file, None, Some(&entry)))
        .await??;
    drop(temporary);
    Ok(draft)
}
