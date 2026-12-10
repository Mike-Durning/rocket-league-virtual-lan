use crate::journal::{JournalEntry, RecoveryReport, TransactionJournal};
use crate::{MapCache, atomic_json, hash_file, synced_copy};
use anyhow::{Context, Result, ensure};
use rl_protocol::MapManifest;
use std::{
    fs,
    path::{Path, PathBuf},
};
pub const MAP_SLOT: &str = "Labs_Utopia_P.upk";

pub struct GameTransaction {
    root: PathBuf,
}
impl GameTransaction {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }
    pub fn pending(&self) -> bool {
        self.root.join("journal.json").exists()
    }
    pub fn prepare(&self, cache: &MapCache, map: &MapManifest, game: &Path) -> Result<()> {
        ensure!(
            !self.pending(),
            "An earlier map transaction needs restoration first"
        );
        cache.verify(map)?;
        let game = game.canonicalize()?;
        let cooked = game.join("TAGame/CookedPCConsole");
        ensure!(
            cooked.join(MAP_SLOT).is_file(),
            "Utopia Retro map slot not found"
        );
        let id = uuid::Uuid::new_v4().to_string();
        let backups = self.root.join(&id);
        fs::create_dir(&backups)?;
        let mut journal = TransactionJournal {
            version: 1,
            id,
            game_executable_hash: crate::game_revision::fingerprint(&game)?,
            game_root: game,
            entries: vec![],
        };
        let mut destinations = std::collections::HashSet::new();
        let mut replacements = Vec::new();
        for file in &map.files {
            let name = if file.path == map.main_file {
                MAP_SLOT.to_string()
            } else {
                Path::new(&file.path)
                    .file_name()
                    .context("Missing asset name")?
                    .to_string_lossy()
                    .into_owned()
            };
            ensure!(
                destinations.insert(name.to_lowercase()),
                "Package filenames collide in game directory"
            );
            let target = cooked.join(&name);
            reject_reparse(&target)?;
            let original = if target.exists() {
                Some(hash_file(&target)?)
            } else {
                None
            };
            if original.as_deref() == Some(file.sha256.as_str()) {
                continue;
            }
            let backup = original
                .as_ref()
                .map(|_| format!("{}.original", journal.entries.len()));
            if let Some(b) = &backup {
                synced_copy(&target, &backups.join(b))?;
                ensure!(
                    hash_file(&backups.join(b))? == *original.as_ref().unwrap(),
                    "Backup verification failed"
                );
            }
            journal.entries.push(JournalEntry {
                filename: name,
                original_hash: original,
                replacement_hash: file.sha256.clone(),
                backup_filename: backup,
            });
            replacements.push(cache.asset_path(map, &file.path)?);
        }
        atomic_json(&self.root.join("journal.json"), &journal)?;
        ensure!(
            !crate::game_revision::changed(&journal)?,
            "Game build changed during preparation; verify launcher files before retrying"
        );
        for (entry, source) in journal.entries.iter().zip(replacements) {
            let target = cooked.join(&entry.filename);
            let current = if target.exists() {
                Some(hash_file(&target)?)
            } else {
                None
            };
            ensure!(
                current == entry.original_hash,
                "Game files changed during preparation; restore before retrying"
            );
            replace_verified(&source, &target, &entry.replacement_hash)?;
        }
        Ok(())
    }
    pub fn restore(&self) -> Result<RecoveryReport> {
        let path = self.root.join("journal.json");
        if !path.exists() {
            return Ok(RecoveryReport::default());
        }
        let journal: TransactionJournal = serde_json::from_reader(fs::File::open(&path)?)?;
        ensure!(
            journal.version == 1 && uuid::Uuid::parse_str(&journal.id).is_ok(),
            "Invalid recovery journal"
        );
        let cooked = journal.game_root.join("TAGame/CookedPCConsole");
        let mut report = RecoveryReport::default();
        let build_changed = crate::game_revision::changed(&journal)?;
        for entry in journal.entries.iter().rev() {
            rl_protocol::safe_relative(&entry.filename)?;
            ensure!(!entry.filename.contains('/'), "Invalid target filename");
            let target = cooked.join(&entry.filename);
            reject_reparse(&target)?;
            let current = if target.exists() {
                Some(hash_file(&target)?)
            } else {
                None
            };
            if current == entry.original_hash {
                continue;
            }
            if build_changed {
                report.conflicts.push(format!(
                    "{}: game build changed; verify files with the launcher before recovery",
                    entry.filename
                ));
                continue;
            }
            if current.is_some() && current.as_deref() != Some(&entry.replacement_hash) {
                report.conflicts.push(entry.filename.clone());
                continue;
            }
            if let Some(original) = &entry.original_hash {
                let backup = entry
                    .backup_filename
                    .as_ref()
                    .context("Missing backup reference")?;
                rl_protocol::safe_relative(backup)?;
                ensure!(!backup.contains('/'), "Invalid backup reference");
                replace_verified(&self.root.join(&journal.id).join(backup), &target, original)?;
            } else if target.exists() {
                fs::remove_file(&target)?;
            }
            report.restored += 1;
        }
        if report.conflicts.is_empty() {
            fs::remove_file(&path)?;
        }
        Ok(report)
    }
}
fn replace_verified(source: &Path, target: &Path, expected: &str) -> Result<()> {
    ensure!(
        hash_file(source)? == expected,
        "Source or backup is corrupted"
    );
    let temp = target.with_file_name(format!(".rllan-{}.tmp", uuid::Uuid::new_v4()));
    synced_copy(source, &temp)?;
    if hash_file(&temp)? != expected {
        let _ = fs::remove_file(&temp);
        anyhow::bail!("Staged file hash mismatch");
    }
    reject_reparse(target)?;
    fs::rename(temp, target)?;
    Ok(())
}
pub fn reject_reparse(path: &Path) -> Result<()> {
    let mut current = Some(path);
    while let Some(p) = current {
        if let Ok(meta) = fs::symlink_metadata(p) {
            ensure!(!meta.file_type().is_symlink(), "Symlink target rejected");
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                ensure!(
                    meta.file_attributes() & 0x400 == 0,
                    "Reparse point target rejected"
                );
            }
        }
        current = p.parent();
    }
    Ok(())
}

#[cfg(test)]
mod tests;
