use super::*;
pub(super) fn reserve(cache: &MapCache, manifest: &MapManifest) -> Result<()> {
    let maps = cache.list()?;
    let size = manifest.files.iter().map(|f| f.size).sum::<u64>();
    let used = maps
        .iter()
        .filter(|m| m.id != manifest.id)
        .flat_map(|m| m.files.iter())
        .map(|f| f.size)
        .sum::<u64>();
    ensure!(
        maps.iter().filter(|m| m.id != manifest.id).count() < 512
            && used + size <= 20 * 1024 * 1024 * 1024,
        "Map cache reached its 512-map / 20 GiB capacity. Remove unused maps before importing or joining another map."
    );
    Ok(())
}
pub(super) fn commit(cache: &MapCache, stage: &Path, manifest: &MapManifest) -> Result<()> {
    let _guard = cache
        .mutations
        .lock()
        .map_err(|_| anyhow::anyhow!("Map cache lock poisoned"))?;
    reserve(cache, manifest)?;
    let target = cache.folder(&manifest.id)?;
    if target.exists() {
        if cache.verify(manifest).is_ok() {
            return Ok(());
        }
        crate::reject_reparse(&target)?;
        // This is the disposable content cache, separate from immutable game recovery backups.
        fs::remove_dir_all(&target)?;
    }
    fs::rename(stage, target)?;
    Ok(())
}

impl MapCache {
    pub fn remove(&self, id: &str) -> Result<()> {
        let _guard = self
            .mutations
            .lock()
            .map_err(|_| anyhow::anyhow!("Map cache lock poisoned"))?;
        let path = self.folder(id)?;
        crate::reject_reparse(&path)?;
        if path.exists() {
            fs::remove_dir_all(path)?;
        }
        Ok(())
    }
}
