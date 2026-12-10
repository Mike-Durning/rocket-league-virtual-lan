use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JournalEntry {
    pub filename: String,
    pub original_hash: Option<String>,
    pub replacement_hash: String,
    pub backup_filename: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransactionJournal {
    pub version: u16,
    pub id: String,
    pub game_root: PathBuf,
    #[serde(default)]
    pub game_executable_hash: Option<String>,
    pub entries: Vec<JournalEntry>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecoveryReport {
    pub restored: usize,
    pub conflicts: Vec<String>,
}
