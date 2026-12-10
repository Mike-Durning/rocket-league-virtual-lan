use super::*;
impl MapCache {
    fn allocate_draft(&self, id: &str) -> Result<PathBuf> {
        let _guard = self
            .mutations
            .lock()
            .map_err(|_| anyhow::anyhow!("Map cache lock poisoned"))?;
        let root = self.root.join("drafts");
        fs::create_dir_all(&root)?;
        let mut pending = 0;
        let mut total = 0;
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if uuid::Uuid::parse_str(name).is_err() || !entry.file_type()?.is_dir() {
                continue;
            }
            let receipt = path.join("draft.json");
            let age = fs::metadata(&receipt)
                .or_else(|_| entry.metadata())?
                .modified()?;
            if SystemTime::now().duration_since(age).unwrap_or_default()
                > Duration::from_secs(7 * 86400)
            {
                crate::reject_reparse(&path)?;
                fs::remove_dir_all(path)?;
            } else {
                total += 1;
                if path.join("payload").exists() {
                    pending += 1;
                }
            }
        }
        ensure!(
            pending < 8 && total < 2048,
            ControlError::new(
                ErrorCode::Busy,
                "Draft storage is full. Apply or discard pending drafts."
            )
        );
        let path = self.draft_dir(id)?;
        fs::create_dir(&path)?;
        fs::create_dir_all(path.join("payload/files"))?;
        Ok(path)
    }

    pub fn stage_import(
        &self,
        source: &Path,
        main: Option<String>,
        catalog: Option<&rl_protocol::CatalogEntry>,
    ) -> Result<ImportDraft> {
        let id = uuid::Uuid::new_v4().to_string();
        let folder = self.allocate_draft(&id)?;
        let result = (|| {
            let files = self.stage_files(source, &folder.join("payload"))?;
            let main_file = main.or_else(|| {
                let mut maps = files
                    .iter()
                    .filter(|f| f.path.to_ascii_lowercase().ends_with(".udk"));
                let first = maps.next();
                if files.len() == 1 {
                    Some(files[0].path.clone())
                } else if maps.next().is_none() {
                    first.map(|f| f.path.clone())
                } else {
                    None
                }
            });
            let mut record = Record {
                draft: ImportDraft {
                    id,
                    revision: 1,
                    source: catalog
                        .map(|e| e.source_url.clone())
                        .unwrap_or_else(|| source.to_string_lossy().into_owned()),
                    name: catalog.map(|e| e.name.clone()).unwrap_or_else(|| {
                        source
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    }),
                    author: catalog
                        .map(|e| e.author.clone())
                        .unwrap_or_else(|| "Local import".into()),
                    source_url: catalog.map(|e| e.source_url.clone()),
                    main_file,
                    files,
                    issues: vec![],
                    map_id: None,
                    applied: false,
                    existing_map: None,
                    destination_changed: false,
                },
                destination: None,
                committing: false,
            };
            record.preview(self)?;
            atomic_json(&folder.join("draft.json"), &record)?;
            Ok(record.into_draft())
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(folder);
        }
        result
    }
}
