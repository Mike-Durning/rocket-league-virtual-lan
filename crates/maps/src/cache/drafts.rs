use super::*;
use rl_protocol::{ControlError, ErrorCode, ImportDraft};
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

mod apply;
mod stage;

#[derive(Serialize, Deserialize)]
struct Record {
    draft: ImportDraft,
    destination: Option<MapManifest>,
    #[serde(default)]
    committing: bool,
}
impl Record {
    fn into_draft(mut self) -> ImportDraft {
        self.draft.existing_map = self
            .destination
            .map(|map| rl_protocol::ExistingMapMetadata {
                name: map.name,
                author: map.author,
                source_url: map.source_url,
            });
        self.draft
    }

    fn proposed(&self) -> MapManifest {
        let draft = &self.draft;
        let mut map = MapManifest {
            id: String::new(),
            name: draft.name.clone(),
            author: draft.author.clone(),
            main_file: draft.main_file.clone().unwrap_or_default(),
            source_url: draft.source_url.clone(),
            files: draft.files.clone(),
        };
        map.id = map.content_id();
        map
    }
    fn preview(&mut self, cache: &MapCache) -> Result<()> {
        let map = self.proposed();
        self.draft.issues.clear();
        self.draft.map_id = None;
        self.destination = None;
        match map.validate() {
            Ok(()) => {
                self.destination = cache.destination(&map.id)?;
                self.draft.map_id = Some(map.id);
            }
            Err(e) => self.draft.issues.push(if self.draft.main_file.is_none() {
                "Choose the main package from the listed files".into()
            } else {
                e.to_string()
            }),
        }
        Ok(())
    }
}

impl MapCache {
    fn draft_dir(&self, id: &str) -> Result<PathBuf> {
        let id = uuid::Uuid::parse_str(id)
            .map_err(|_| ControlError::new(ErrorCode::Invalid, "Invalid draft ID"))?;
        Ok(self.root.join("drafts").join(id.to_string()))
    }

    fn draft_record(&self, id: &str) -> Result<Record> {
        let file = fs::File::open(self.draft_dir(id)?.join("draft.json")).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                anyhow::Error::from(ControlError::new(
                    ErrorCode::NotFound,
                    "Unknown or expired draft",
                ))
            } else {
                e.into()
            }
        })?;
        Ok(serde_json::from_reader(file)?)
    }

    fn destination(&self, id: &str) -> Result<Option<MapManifest>> {
        if self.folder(id)?.try_exists()? {
            Ok(Some(self.load(id)?))
        } else {
            Ok(None)
        }
    }

    pub fn inspect_draft(&self, id: &str) -> Result<ImportDraft> {
        let mut record = self.draft_record(id)?;
        if !record.draft.applied
            && !record.committing
            && let Some(id) = &record.draft.map_id
        {
            match self.destination(id) {
                Ok(current) => record.draft.destination_changed = current != record.destination,
                Err(error) => {
                    record.draft.destination_changed = true;
                    record
                        .draft
                        .issues
                        .push(format!("Cannot read the cached map: {error}"));
                }
            }
        }
        Ok(record.into_draft())
    }

    pub fn edit_draft(
        &self,
        id: &str,
        revision: u64,
        main: String,
        name: String,
        author: String,
    ) -> Result<ImportDraft> {
        let _guard = self
            .mutations
            .lock()
            .map_err(|_| anyhow::anyhow!("Map cache lock poisoned"))?;
        let mut record = self.draft_record(id)?;
        ensure!(
            record.draft.revision == revision && !record.draft.applied && !record.committing,
            ControlError::new(
                ErrorCode::Conflict,
                "The draft changed. Inspect its current revision."
            )
        );
        record.draft.name = name;
        record.draft.author = author;
        record.draft.main_file = Some(main);
        record.draft.revision += 1;
        record.preview(self)?;
        atomic_json(&self.draft_dir(id)?.join("draft.json"), &record)?;
        Ok(record.into_draft())
    }

    pub fn discard_draft(&self, id: &str, revision: u64) -> Result<()> {
        let _guard = self
            .mutations
            .lock()
            .map_err(|_| anyhow::anyhow!("Map cache lock poisoned"))?;
        let record = self.draft_record(id)?;
        ensure!(
            record.draft.revision == revision && !record.draft.applied && !record.committing,
            ControlError::new(
                ErrorCode::Conflict,
                "Only the current, unapplied draft can be discarded"
            )
        );
        let path = self.draft_dir(id)?;
        crate::reject_reparse(&path)?;
        Ok(fs::remove_dir_all(path)?)
    }
}

#[cfg(test)]
mod tests;
