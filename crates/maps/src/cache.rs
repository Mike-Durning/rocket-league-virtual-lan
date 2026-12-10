use crate::{atomic_json, extract_map_zip, hash_file, synced_copy};
use anyhow::{Context, Result, ensure};
use rl_protocol::{MAX_MAP_BYTES, MAX_MAP_FILES, MapFile, MapManifest, safe_relative};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct MapCache {
    root: PathBuf,
    mutations: std::sync::Arc<std::sync::Mutex<()>>,
}
impl MapCache {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("maps"))?;
        fs::create_dir_all(root.join("staging"))?;
        Ok(Self {
            root,
            mutations: Default::default(),
        })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn folder(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            id.len() == 64 && hex::decode(id)?.len() == 32,
            "Invalid map ID"
        );
        Ok(self.root.join("maps").join(id))
    }
    pub fn load(&self, id: &str) -> Result<MapManifest> {
        let m: MapManifest =
            serde_json::from_reader(fs::File::open(self.folder(id)?.join("manifest.json"))?)?;
        m.validate()?;
        ensure!(m.id == id, "Cache ID mismatch");
        Ok(m)
    }
    pub fn list(&self) -> Result<Vec<MapManifest>> {
        let mut maps = Vec::new();
        for entry in fs::read_dir(self.root.join("maps"))?.take(10_000) {
            let entry = entry?;
            if let Some(id) = entry.file_name().to_str()
                && let Ok(m) = self.load(id)
            {
                maps.push(m);
            }
        }
        maps.sort_by_key(|a| a.name.to_lowercase());
        Ok(maps)
    }
    pub fn verify(&self, m: &MapManifest) -> Result<()> {
        m.validate()?;
        for f in &m.files {
            let p = self.asset_path(m, &f.path)?;
            ensure!(
                fs::metadata(&p)?.len() == f.size && hash_file(&p)? == f.sha256,
                "Cache verification failed: {}",
                f.path
            );
        }
        Ok(())
    }
    pub fn asset_path(&self, m: &MapManifest, name: &str) -> Result<PathBuf> {
        safe_relative(name)?;
        ensure!(
            m.files.iter().any(|f| f.path == name),
            "Asset is not in manifest"
        );
        Ok(self.folder(&m.id)?.join("files").join(name))
    }
    pub fn import(&self, source: &Path, main: Option<&str>) -> Result<MapManifest> {
        let stage = self
            .root
            .join("staging")
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(stage.join("files"))?;
        let result = self.import_inner(source, main, &stage);
        if stage.exists() {
            let _ = fs::remove_dir_all(&stage);
        }
        result
    }
    fn import_inner(&self, source: &Path, main: Option<&str>, stage: &Path) -> Result<MapManifest> {
        let files = self.stage_files(source, stage)?;
        let candidates: Vec<_> = files
            .iter()
            .filter(|f| f.path.to_lowercase().ends_with(".udk"))
            .collect();
        let main_file = match main {
            Some(n) => n.into(),
            None if candidates.len() == 1 => candidates[0].path.clone(),
            None if files.len() == 1 => files[0].path.clone(),
            _ => anyhow::bail!("Multiple packages found; specify the main map's relative filename"),
        };
        let mut manifest = MapManifest {
            id: String::new(),
            name: source
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            author: "Local import".into(),
            source_url: None,
            main_file,
            files,
        };
        manifest.id = manifest.content_id();
        manifest.validate()?;
        atomic_json(&stage.join("manifest.json"), &manifest)?;
        capacity::commit(self, stage, &manifest)?;
        Ok(manifest)
    }
    /// Freeze source bytes in an engine-owned staging folder before calculating a proposal.
    pub(super) fn stage_files(&self, source: &Path, stage: &Path) -> Result<Vec<MapFile>> {
        let input = source.canonicalize()?;
        ensure!(
            !stage.canonicalize()?.starts_with(&input),
            "The import source contains its own staging folder"
        );
        crate::reject_reparse(source)?;
        let files_dir = stage.join("files");
        if source.is_dir() {
            copy_tree(source, &files_dir, &mut 0, &mut 0)?;
        } else if source
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            extract_map_zip(source, &files_dir)?;
        } else {
            let name = source
                .file_name()
                .and_then(|n| n.to_str())
                .context("Invalid map filename")?;
            safe_relative(name)?;
            ensure!(is_package(name), "Import a .udk, .upk, folder, or ZIP");
            ensure!(
                fs::metadata(source)?.len() <= MAX_MAP_BYTES,
                "Map too large"
            );
            synced_copy(source, &files_dir.join(name))?;
        }
        let mut files = Vec::new();
        collect_files(&files_dir, &files_dir, &mut files)?;
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(files)
    }
    pub fn commit_received(&self, stage: &Path, manifest: &MapManifest) -> Result<()> {
        manifest.validate()?;
        ensure!(
            stage.starts_with(self.root.join("staging")),
            "Invalid staging directory"
        );
        for f in &manifest.files {
            let p = stage.join("files").join(&f.path);
            ensure!(
                fs::metadata(&p)?.len() == f.size && hash_file(&p)? == f.sha256,
                "Received asset verification failed"
            );
        }
        atomic_json(&stage.join("manifest.json"), manifest)?;
        capacity::commit(self, stage, manifest)?;
        Ok(())
    }
}

mod import_tree;
use import_tree::{collect_files, copy_tree, is_package};

mod capacity;

mod drafts;
