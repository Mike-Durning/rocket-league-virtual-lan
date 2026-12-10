use anyhow::Result;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    path::Path,
    sync::mpsc::{Receiver, sync_channel},
    time::Duration,
};

pub(super) fn start(root: &Path) -> Result<(Receiver<()>, RecommendedWatcher)> {
    let (tx, rx) = sync_channel(1);
    let owned = root.to_owned();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let changed = event.map_or(true, |e| {
            !e.kind.is_access()
                && (e.need_rescan()
                    || e.paths.iter().any(|p| {
                        let Ok(path) = p.strip_prefix(&owned) else {
                            return false;
                        };
                        let name = path.to_string_lossy();
                        matches!(
                            name.as_ref(),
                            "Cargo.toml" | "Cargo.lock" | "rust-toolchain.toml"
                        ) || [".cargo", "apps", "crates", "xtask", "config", "packaging"]
                            .iter()
                            .any(|dir| path.starts_with(dir))
                    }))
        });
        if changed {
            let _ = tx.try_send(());
        }
    })?;
    watcher.watch(root, RecursiveMode::NonRecursive)?;
    for dir in [".cargo", "apps", "crates", "xtask", "config", "packaging"] {
        watcher.watch(&root.join(dir), RecursiveMode::Recursive)?;
    }
    Ok((rx, watcher))
}
pub(super) fn debounce(events: &Receiver<()>) {
    while events.recv_timeout(Duration::from_millis(350)).is_ok() {}
}
