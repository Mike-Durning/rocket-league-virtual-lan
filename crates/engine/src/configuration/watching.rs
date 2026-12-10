use anyhow::Result;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use tokio::sync::mpsc;

pub(crate) fn watch(root: &Path) -> Result<(RecommendedWatcher, mpsc::Receiver<()>)> {
    let (tx, rx) = mpsc::channel(1);
    let initial = tx.clone();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let relevant = match event {
            Ok(e) => {
                !e.kind.is_access()
                    && (e.need_rescan()
                        || e.paths.iter().any(|p| {
                            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                                n.eq_ignore_ascii_case("engine.json")
                                    || n.eq_ignore_ascii_case("frontend.json")
                            })
                        }))
            }
            Err(_) => true,
        };
        if relevant {
            let _ = tx.try_send(());
        }
    })?;
    watcher.watch(root, RecursiveMode::NonRecursive)?;
    let _ = initial.try_send(());
    Ok((watcher, rx))
}
