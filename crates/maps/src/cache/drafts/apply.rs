use super::*;

impl MapCache {
    /// The receipt and map directory are separate filesystem records. Mark the intent
    /// before renaming so a retry after a crash can recognize the exact committed map.
    pub fn apply_draft(&self, id: &str, revision: u64) -> Result<MapManifest> {
        let folder = self.draft_dir(id)?;
        let payload = folder.join("payload");
        let receipt = folder.join("draft.json");
        let reviewed = self.draft_record(id)?;
        let map = reviewed.proposed();
        ensure!(
            reviewed.draft.revision == revision,
            ControlError::new(ErrorCode::Conflict, "Stale draft revision")
        );
        map.validate()?;
        if reviewed.draft.applied {
            return Ok(map);
        }
        let verified = (|| -> Result<()> {
            if payload.exists() {
                for file in &map.files {
                    let path = payload.join("files").join(&file.path);
                    crate::reject_reparse(&path)?;
                    ensure!(
                        fs::metadata(&path)?.len() == file.size && hash_file(&path)? == file.sha256,
                        "Staged bytes have changed"
                    );
                }
            }
            Ok(())
        })();
        let _guard = self
            .mutations
            .lock()
            .map_err(|_| anyhow::anyhow!("Map cache lock poisoned"))?;
        let mut record = self.draft_record(id)?;
        ensure!(
            record.draft.revision == revision,
            ControlError::new(ErrorCode::Conflict, "Stale draft revision")
        );
        if record.draft.applied {
            return Ok(map);
        }
        verified?;
        let current = self.destination(&map.id)?;
        if record.committing && current.as_ref() == Some(&map) {
            self.verify(&map)?;
        } else {
            ensure!(
                current == record.destination,
                ControlError::new(
                    ErrorCode::Conflict,
                    "Destination changed after staging. Inspect and revise the draft."
                )
            );
            capacity::reserve(self, &map)?;
            record.committing = true;
            atomic_json(&receipt, &record)?;
            if current.is_some() {
                self.verify(&map)?;
                atomic_json(&self.folder(&map.id)?.join("manifest.json"), &map)?;
            } else {
                atomic_json(&payload.join("manifest.json"), &map)?;
                fs::rename(&payload, self.folder(&map.id)?)?;
            }
        }
        record.draft.applied = true;
        record.committing = false;
        atomic_json(&receipt, &record)?;
        if payload.exists()
            && let Err(e) = fs::remove_dir_all(&payload)
        {
            tracing::warn!(error=%e,"Committed draft cleanup deferred to retention");
        }
        Ok(map)
    }
}
