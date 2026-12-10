use crate::ControlError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Succeeded,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub operation: String,
    pub state: JobState,
    #[serde(default)]
    pub unread: bool,
    pub submitted_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ControlError>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct JobPage {
    pub jobs: Vec<Job>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExistingMapMetadata {
    pub name: String,
    pub author: String,
    pub source_url: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportDraft {
    pub id: String,
    pub revision: u64,
    pub source: String,
    pub name: String,
    pub author: String,
    pub source_url: Option<String>,
    pub main_file: Option<String>,
    pub files: Vec<crate::MapFile>,
    pub issues: Vec<String>,
    pub map_id: Option<String>,
    pub applied: bool,
    /// Cached metadata captured when this revision was prepared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_map: Option<ExistingMapMetadata>,
    /// The cached destination changed since review. An edit prepares a new revision.
    #[serde(default)]
    pub destination_changed: bool,
}
