use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

pub const MAX_MAP_BYTES: u64 = 4 * 1024 * 1024 * 1024;
pub const MAX_MAP_FILES: usize = 4096;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MapManifest {
    pub id: String,
    pub name: String,
    pub author: String,
    pub source_url: Option<String>,
    pub main_file: String,
    pub files: Vec<MapFile>,
}

pub fn safe_relative(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && name.len() <= 240,
        "Invalid relative path length"
    );
    ensure!(
        !name.contains(['\\', ':', '\0']),
        "Invalid path separator or device path"
    );
    for part in name.split('/') {
        ensure!(
            !part.is_empty() && part != "." && part != "..",
            "Path traversal rejected"
        );
        ensure!(!part.ends_with(['.', ' ']), "Windows path alias rejected");
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        ensure!(
            !matches!(
                stem.as_str(),
                "CON"
                    | "PRN"
                    | "AUX"
                    | "NUL"
                    | "COM1"
                    | "COM2"
                    | "COM3"
                    | "COM4"
                    | "COM5"
                    | "COM6"
                    | "COM7"
                    | "COM8"
                    | "COM9"
                    | "LPT1"
                    | "LPT2"
                    | "LPT3"
                    | "LPT4"
                    | "LPT5"
                    | "LPT6"
                    | "LPT7"
                    | "LPT8"
                    | "LPT9"
                    | "COM0"
                    | "LPT0"
                    | "COM¹"
                    | "COM²"
                    | "COM³"
                    | "LPT¹"
                    | "LPT²"
                    | "LPT³"
                    | "CONIN$"
                    | "CONOUT$"
                    | "CLOCK$"
            ),
            "Windows device name rejected"
        );
        ensure!(
            !part
                .chars()
                .any(|c| c.is_control() || "<>\"|?*".contains(c)),
            "Invalid path character"
        );
    }
    Ok(())
}

impl MapManifest {
    pub fn content_id(&self) -> String {
        let mut files = self.files.clone();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut hash = Sha256::new();
        hash.update(b"rllan-map-v1\0");
        hash.update(self.main_file.as_bytes());
        hash.update([0]);
        for file in files {
            hash.update(file.path.as_bytes());
            hash.update([0]);
            hash.update(file.sha256.as_bytes());
            hash.update(file.size.to_le_bytes());
        }
        hex::encode(hash.finalize())
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.files.is_empty() && self.files.len() <= MAX_MAP_FILES,
            "Invalid map file count"
        );
        ensure!(
            !self.name.is_empty() && self.name.len() <= 160 && self.author.len() <= 160,
            "Invalid map metadata"
        );
        safe_relative(&self.main_file)?;
        let mut names = HashSet::new();
        let mut total = 0u64;
        for file in &self.files {
            safe_relative(&file.path)?;
            let lower = file.path.to_ascii_lowercase();
            ensure!(
                lower.ends_with(".upk") || lower.ends_with(".udk"),
                "Only Unreal map/package files are allowed"
            );
            ensure!(names.insert(lower), "Case-insensitive filename collision");
            ensure!(
                file.sha256.len() == 64 && hex::decode(&file.sha256)?.len() == 32,
                "Invalid file hash"
            );
            total = total
                .checked_add(file.size)
                .ok_or_else(|| anyhow::anyhow!("Map size overflow"))?;
        }
        ensure!(total <= MAX_MAP_BYTES, "Map exceeds 4 GiB limit");
        ensure!(
            self.files.iter().any(|f| f.path == self.main_file),
            "Main map is missing"
        );
        if self.id != self.content_id() {
            bail!("Map manifest content ID does not match");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_windows_and_archive_aliases() {
        for p in [
            "../x.upk",
            "/x.upk",
            "a\\x.upk",
            "CON.upk",
            "COM¹.upk",
            "LPT².udk",
            "CONOUT$.udk",
            "x.upk:ads",
            "a./x.upk",
            "a//x.upk",
        ] {
            assert!(safe_relative(p).is_err(), "{p}");
        }
        safe_relative("textures/Material.upk").unwrap();
    }
}
