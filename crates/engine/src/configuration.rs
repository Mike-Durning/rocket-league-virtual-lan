//! The room actor owns the effective pair. A typed edit must match the preceding
//! document both in memory and on disk. Editors may replace either file independently.
use crate::{preferences::Preferences, runtime::Engine};
use anyhow::{Result, ensure};
use rl_protocol::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
mod watching;
pub(crate) use watching::watch;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EngineDocument {
    pub schema_version: u32,
    pub options: EngineOptions,
    pub preferences: Preferences,
}

trait Valid {
    fn validate(&self) -> Result<()>;
}
impl Valid for EngineDocument {
    fn validate(&self) -> Result<()> {
        ensure!(self.schema_version == 1, "Unsupported engine.json schema");
        ensure!(
            (1..=3600).contains(&self.options.idle_seconds),
            "Idle grace must be between 1 and 3600 seconds"
        );
        self.preferences.validate()
    }
}
impl Valid for FrontendSettings {
    fn validate(&self) -> Result<()> {
        ensure!(self.schema_version == 1, "Unsupported frontend.json schema");
        let mut pages = self.navigation.clone();
        pages.sort();
        ensure!(
            pages == ["friends", "maps", "play", "rooms", "settings"],
            "Navigation must contain each companion page exactly once"
        );
        if let Some(w) = &self.window {
            ensure!(
                (320..=32768).contains(&w.width) && (240..=32768).contains(&w.height),
                "Invalid window dimensions"
            );
        }
        Ok(())
    }
}

struct Document<T> {
    path: PathBuf,
    backup: PathBuf,
    value: T,
    pub error: Option<String>,
}
fn read<T: DeserializeOwned + Valid>(path: &Path) -> Result<T> {
    let file = fs::File::open(path)?;
    ensure!(
        file.metadata()?.len() <= 1024 * 1024,
        "Configuration exceeds 1 MiB"
    );
    let value: T = serde_json::from_reader(file)?;
    value.validate()?;
    Ok(value)
}
impl<T: Clone + PartialEq + DeserializeOwned + Serialize + Valid> Document<T> {
    fn open(root: &Path, name: &str, default: T) -> Result<Self> {
        let path = root.join(name);
        let backup = root.join("config-recovery").join(name);
        if !path.try_exists()? && !backup.try_exists()? {
            rl_maps::atomic_json(&path, &default)?;
        }
        let (value, error) = match read(&path) {
            Ok(value) => {
                rl_maps::atomic_json(&backup, &value)?;
                (value, None)
            }
            Err(e) => (
                read(&backup).unwrap_or(default),
                Some(format!("{name}: {e}")),
            ),
        };
        Ok(Self {
            path,
            backup,
            value,
            error,
        })
    }
    fn revision(&self) -> String {
        hex::encode(Sha256::digest(
            serde_json::to_vec(&self.value).expect("serializable configuration"),
        ))
    }
    fn refresh(&mut self) -> bool {
        let previous = self.error.take();
        match read::<T>(&self.path) {
            Ok(next) if next != self.value => {
                self.value = next;
                self.error = rl_maps::atomic_json(&self.backup, &self.value)
                    .err()
                    .map(|e| e.to_string());
                true
            }
            Ok(_) => previous.is_some(),
            Err(e) => {
                self.error = Some(format!(
                    "{}: {e}",
                    self.path.file_name().unwrap().to_string_lossy()
                ));
                previous != self.error
            }
        }
    }
    fn replace(&mut self, expected: &str, next: T) -> Result<()> {
        ensure!(
            expected == self.revision(),
            ControlError::new(
                ErrorCode::Conflict,
                "Configuration revision changed. Read settings again."
            )
        );
        next.validate()?;
        let mut temp = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        serde_json::to_writer_pretty(&mut temp, &next)?;
        temp.write_all(b"\n")?;
        temp.as_file().sync_all()?;
        ensure!(
            read::<T>(&self.path).is_ok_and(|disk| disk == self.value),
            ControlError::new(
                ErrorCode::Conflict,
                "An external editor changed or removed this document. Its contents were preserved."
            )
        );
        temp.persist(&self.path)?;
        self.value = next;
        self.error = rl_maps::atomic_json(&self.backup, &self.value)
            .err()
            .map(|e| e.to_string());
        Ok(())
    }
}
pub(crate) struct Configuration {
    engine: Document<EngineDocument>,
    frontend: Document<FrontendSettings>,
}
impl Configuration {
    pub fn open(root: &Path) -> Result<Self> {
        let legacy = root.join("preferences.json");
        let prefs = if !root.join("engine.json").exists()
            && !root.join("config-recovery/engine.json").exists()
            && legacy.exists()
        {
            serde_json::from_reader(fs::File::open(legacy)?)?
        } else {
            Preferences::default()
        };
        let engine = Document::open(
            root,
            "engine.json",
            EngineDocument {
                schema_version: 1,
                options: Default::default(),
                preferences: prefs,
            },
        )?;
        let frontend = Document::open(root, "frontend.json", FrontendSettings::default())?;
        Ok(Self { engine, frontend })
    }
    pub fn prefs(&self) -> Preferences {
        self.engine.value.preferences.clone()
    }
    pub fn view(&self) -> SettingsView {
        SettingsView {
            engine: self.engine.value.options.clone(),
            frontend: self.frontend.value.clone(),
            engine_revision: self.engine.revision(),
            frontend_revision: self.frontend.revision(),
            engine_error: self.engine.error.clone(),
            frontend_error: self.frontend.error.clone(),
        }
    }
    pub fn refresh(&mut self) -> bool {
        let a = self.engine.refresh();
        self.frontend.refresh() || a
    }
}

mod patches;
