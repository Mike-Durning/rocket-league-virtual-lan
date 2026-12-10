use anyhow::{Result, ensure};
use std::path::Path;
pub(crate) fn remove_installation() -> Result<()> {
    let root = rl_platform::installed_root().canonicalize()?;
    ensure!(
        root.file_name().is_some_and(|n| n == "RLLanCompanion"),
        "Unexpected installation directory"
    );
    rl_maps::reject_reparse(&root)?;
    clean(&root)?;
    Ok(())
}
fn clean(path: &Path) -> Result<()> {
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let child = entry.path();
        rl_maps::reject_reparse(&child)?;
        if entry.file_type()?.is_dir() {
            clean(&child)?;
            let _ = std::fs::remove_dir(&child);
        } else if std::fs::remove_file(&child).is_err() {
            // In-use installer/launcher files are deleted by Windows at reboot.
            rl_platform::delete_after_reboot(&child)?;
        }
    }
    let _ = std::fs::remove_dir(path);
    Ok(())
}
