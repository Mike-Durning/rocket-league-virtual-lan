use crate::SessionEvent;
use anyhow::{Result, ensure};
use iroh::endpoint::Connection;
use rl_maps::MapCache;
use rl_protocol::*;
use std::sync::Arc;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::mpsc,
};
use tokio_util::sync::CancellationToken;

pub(crate) fn serve(
    connection: Connection,
    cache: Arc<MapCache>,
    manifest: Option<MapManifest>,
    cancel: CancellationToken,
) {
    tokio::spawn(async move {
        let Some(manifest) = manifest else {
            return;
        };
        loop {
            tokio::select! { _=cancel.cancelled()=>break, stream=connection.accept_bi()=> {
                let Ok((mut send, mut recv))=stream else { break; };
                let _=send.set_priority(-10);
                let result:Result<()> = async {
                    let request:PeerControl=tokio::time::timeout(std::time::Duration::from_secs(15),read_message(&mut recv)).await??;
                    let PeerControl::RequestAsset{map_id,path}=request else { anyhow::bail!("Expected asset request"); };
                    ensure!(map_id==manifest.id,"Map does not belong to room");
                    let metadata=manifest.files.iter().find(|f|f.path==path).ok_or_else(||anyhow::anyhow!("Unlisted asset"))?;
                    let mut file=tokio::fs::File::open(cache.asset_path(&manifest,&path)?).await?;
                    write_message(&mut send,&PeerControl::AssetHeader{size:metadata.size,sha256:metadata.sha256.clone()}).await?;
                    let mut buffer=vec![0u8;64*1024];
                    loop {
                        let n=file.read(&mut buffer).await?; if n==0 { break; }
                        tokio::select!{ _=cancel.cancelled()=>anyhow::bail!("Cancelled"), r=send.write_all(&buffer[..n])=>{r?;} }
                        // One bounded chunk per scheduling turn; game datagrams never await this stream.
                        tokio::task::yield_now().await;
                    }
                    send.finish()?; Ok(())
                }.await;
                if result.is_err(){ let _=send.reset(1u32.into()); }
            }}
        }
    });
}
pub(crate) async fn synchronize(
    connection: Connection,
    cache: MapCache,
    manifest: MapManifest,
    events: mpsc::Sender<SessionEvent>,
    cancel: CancellationToken,
) -> Result<()> {
    manifest.validate()?;
    let check = cache.clone();
    let m = manifest.clone();
    if tokio::task::spawn_blocking(move || check.verify(&m))
        .await?
        .is_ok()
    {
        events.send(SessionEvent::MapReady(manifest)).await?;
        return Ok(());
    }
    let staging = cache.root().join("staging");
    tokio::fs::create_dir_all(&staging).await?;
    let temporary = tempfile::tempdir_in(staging)?;
    let stage = temporary.path().to_path_buf();
    tokio::fs::create_dir_all(stage.join("files")).await?;
    let total = manifest.files.iter().map(|f| f.size).sum::<u64>().max(1);
    let mut done = 0u64;
    let mut progress_at = std::time::Instant::now();
    for f in &manifest.files {
        let (mut send, mut recv) = connection.open_bi().await?;
        let _ = send.set_priority(-10);
        write_message(
            &mut send,
            &PeerControl::RequestAsset {
                map_id: manifest.id.clone(),
                path: f.path.clone(),
            },
        )
        .await?;
        send.finish()?;
        let header: PeerControl = read_message(&mut recv).await?;
        let PeerControl::AssetHeader { size, sha256 } = header else {
            anyhow::bail!("Invalid asset header");
        };
        ensure!(
            size == f.size && sha256 == f.sha256,
            "Asset header mismatch"
        );
        let target = stage.join("files").join(&f.path);
        tokio::fs::create_dir_all(target.parent().unwrap()).await?;
        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)
            .await?;
        let mut left = size;
        let mut buffer = vec![0u8; 64 * 1024];
        while left > 0 {
            let take = (left as usize).min(buffer.len());
            let n = tokio::select! {_=cancel.cancelled()=>anyhow::bail!("Cancelled"),r=tokio::time::timeout(std::time::Duration::from_secs(30),recv.read(&mut buffer[..take]))=>r??.ok_or_else(||anyhow::anyhow!("Asset truncated"))?};
            ensure!(n > 0, "Asset truncated");
            file.write_all(&buffer[..n]).await?;
            left -= n as u64;
            done += n as u64;
            if progress_at.elapsed().as_millis() >= 250 || done == total {
                let _ = events.try_send(SessionEvent::Progress(done as f32 / total as f32));
                progress_at = std::time::Instant::now();
            }
        }
        file.sync_all().await?;
    }
    let c = cache.clone();
    let m = manifest.clone();
    tokio::task::spawn_blocking(move || c.commit_received(&stage, &m)).await??;
    events.send(SessionEvent::MapReady(manifest)).await?;
    Ok(())
}
