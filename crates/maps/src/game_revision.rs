use anyhow::Result;
use std::path::Path;
pub(crate) fn fingerprint(root: &Path) -> Result<Option<String>> {
    let executable = root.join("Binaries/Win64/RocketLeague.exe");
    if executable.is_file() {
        crate::hash_file(&executable).map(Some)
    } else {
        Ok(None)
    }
}
pub(crate) fn changed(journal: &crate::TransactionJournal) -> Result<bool> {
    Ok(journal.game_executable_hash.is_some()
        && fingerprint(&journal.game_root)? != journal.game_executable_hash)
}
