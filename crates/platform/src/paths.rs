use anyhow::{Context, Result};
use std::path::PathBuf;
pub fn data_root() -> Result<PathBuf> {
    let dirs = directories::BaseDirs::new().context("Cannot locate user data directory")?;
    let root = dirs.data_local_dir().join("RLLanCompanion");
    std::fs::create_dir_all(&root)?;
    Ok(root)
}
pub fn machine_root() -> PathBuf {
    PathBuf::from(std::env::var_os("PROGRAMDATA").unwrap_or_else(|| "C:\\ProgramData".into()))
        .join("RLLanCompanion")
}
pub fn installed_root() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into()))
        .join("RLLanCompanion")
}
