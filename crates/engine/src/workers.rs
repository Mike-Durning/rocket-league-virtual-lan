use crate::{
    control::{Access, Work, error},
    downloads::stage_download,
};
use anyhow::Result;
use rl_protocol::*;
use serde_json::json;
use std::{path::PathBuf, sync::Arc};
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
};

/// Two concurrent imports allow independent directory copies/hashes without consuming the
/// room actor or short request slots. Each accepted job remains owned by the profile.
pub(crate) async fn imports(
    mut queue: mpsc::Receiver<Work>,
    api: Arc<Access>,
    client: reqwest::Client,
    root: PathBuf,
    progress: watch::Sender<Option<f32>>,
) -> Result<()> {
    let mut tasks = JoinSet::new();
    let mut drain = api.stopped.subscribe();
    let mut closed = false;
    loop {
        if *drain.borrow_and_update() {
            queue.close();
        }
        if closed && tasks.is_empty() {
            return Ok(());
        }
        tokio::select! {
            result = tasks.join_next(), if !tasks.is_empty() => { if let Some(r) = result { r??; } }
            _ = drain.changed(), if !queue.is_closed() => {}
            item = queue.recv(), if !closed && tasks.len() < 2 => match item {
                Some(work) => {
                    let (api, client, root, progress) = (api.clone(), client.clone(), root.clone(), progress.clone());
                    tasks.spawn(async move {
                        api.record(&work.id, None).await?;
                        let result = stage(&api, work.command, work.generation, client, root, progress).await;
                        api.record(&work.id, Some(result.map_err(error))).await
                    });
                }
                None => closed = true,
            },
        }
    }
}

async fn stage(
    api: &Access,
    command: AppCommand,
    generation: u64,
    client: reqwest::Client,
    root: PathBuf,
    progress: watch::Sender<Option<f32>>,
) -> Result<serde_json::Value> {
    let cache = api.cache.clone();
    let draft = match command {
        AppCommand::StageImport { path, main_file } => {
            tokio::task::spawn_blocking(move || {
                cache.stage_import(std::path::Path::new(&path), main_file, None)
            })
            .await??
        }
        AppCommand::DownloadMap { entry } => {
            let mut views = api.views.clone();
            {
                let view = views.borrow();
                anyhow::ensure!(view.room.is_none(), "Downloads are paused during sessions");
                anyhow::ensure!(
                    view.catalog
                        .iter()
                        .any(|e| e.download_url == entry.download_url
                            && e.source_url == entry.source_url
                            && e.author == entry.author
                            && e.name == entry.name),
                    "Refresh the catalog and select its current entry"
                );
            }
            let result = tokio::select! {
                draft = stage_download(&client, cache, &root, entry, api.cancel.subscribe(), generation, &progress) => draft,
                _ = views.wait_for(|view| view.room.is_some()) => Err(anyhow::anyhow!("Download paused for an active room")),
            };
            progress.send_replace(None);
            result?
        }
        _ => anyhow::bail!("Expected an import operation"),
    };
    Ok(
        json!({"draft_id":draft.id, "revision":draft.revision, "file_count":draft.files.len(), "issues":draft.issues}),
    )
}
