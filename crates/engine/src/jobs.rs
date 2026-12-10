//! Durable admission, idempotency and results. The profile lock is held before this store opens.
use anyhow::{Result, ensure};
use redb::{Database, ReadableDatabase, ReadableTable, ReadableTableMetadata, TableDefinition};
use rl_protocol::{ControlError, ControlResult, ErrorCode, Job, JobState};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const JOBS: TableDefinition<&str, &[u8]> = TableDefinition::new("jobs_v1");
const REQUESTS: TableDefinition<&str, &str> = TableDefinition::new("job_requests_v1");
const ORDER: TableDefinition<&str, &str> = TableDefinition::new("job_order_v1");
const UNREAD: TableDefinition<&str, u8> = TableDefinition::new("job_unread_v1");
const WEEK_MS: u64 = 7 * 86_400_000;

#[derive(Serialize, Deserialize)]
struct Stored {
    job: Job,
    request: String,
    fingerprint: String,
}

pub(crate) struct JobStore(Database);
impl JobStore {
    pub fn open(path: &Path) -> Result<Self> {
        let store = Self(Database::create(path)?);
        let tx = store.0.begin_write()?;
        {
            let mut jobs = tx.open_table(JOBS)?;
            tx.open_table(REQUESTS)?;
            tx.open_table(ORDER)?;
            let mut unread = tx.open_table(UNREAD)?;
            let mut interrupted = Vec::new();
            for row in jobs.iter()? {
                let (_, bytes) = row?;
                let mut entry: Stored = serde_json::from_slice(bytes.value())?;
                if matches!(entry.job.state, JobState::Queued | JobState::Running) {
                    entry.job.state = JobState::Failed;
                    if let Some(kind) = notifications::outcome(&entry.job) {
                        entry.job.unread = true;
                        unread.insert(entry.job.id.as_str(), kind)?;
                    }
                    entry.job.error = Some(ControlError::new(
                        ErrorCode::Internal,
                        "Engine interrupted. Inspect the destination before retrying.",
                    ));
                    interrupted.push(entry);
                }
            }
            for entry in interrupted {
                jobs.insert(
                    entry.job.id.as_str(),
                    serde_json::to_vec(&entry)?.as_slice(),
                )?;
            }
        }
        tx.commit()?;
        Ok(store)
    }

    pub fn existing(&self, request: &str, fingerprint: &str) -> Result<Option<Job>> {
        let read = self.0.begin_read()?;
        let requests = read.open_table(REQUESTS)?;
        let Some(id) = requests.get(request)? else {
            return Ok(None);
        };
        let bytes = read
            .open_table(JOBS)?
            .get(id.value())?
            .ok_or_else(|| anyhow::anyhow!("Missing job record"))?;
        let entry: Stored = serde_json::from_slice(bytes.value())?;
        ensure!(
            entry.fingerprint == fingerprint,
            ControlError::new(
                ErrorCode::Conflict,
                "This request ID already belongs to different inputs"
            )
        );
        Ok(Some(entry.job))
    }

    pub fn accept(&self, request: String, fingerprint: String, operation: String) -> Result<Job> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
        let job = Job {
            id: uuid::Uuid::new_v4().to_string(),
            operation,
            state: JobState::Queued,
            unread: false,
            submitted_ms: now,
            result: None,
            error: None,
        };
        let entry = Stored {
            job: job.clone(),
            request,
            fingerprint,
        };
        let tx = self.0.begin_write()?;
        {
            let mut jobs = tx.open_table(JOBS)?;
            let mut requests = tx.open_table(REQUESTS)?;
            let mut order = tx.open_table(ORDER)?;
            let mut count = jobs.len()?;
            let mut expired = vec![];
            for item in order.iter()? {
                let (key, id) = item?;
                let stored: Stored =
                    serde_json::from_slice(jobs.get(id.value())?.unwrap().value())?;
                if count < 2048 && now.saturating_sub(stored.job.submitted_ms) <= WEEK_MS {
                    break;
                }
                if matches!(stored.job.state, JobState::Succeeded | JobState::Failed) {
                    expired.push((key.value().to_owned(), stored));
                    count -= 1;
                }
            }
            for (key, old) in expired {
                order.remove(key.as_str())?;
                tx.open_table(UNREAD)?.remove(old.job.id.as_str())?;
                requests.remove(old.request.as_str())?;
                jobs.remove(old.job.id.as_str())?;
            }
            jobs.insert(job.id.as_str(), serde_json::to_vec(&entry)?.as_slice())?;
            requests.insert(entry.request.as_str(), job.id.as_str())?;
            order.insert(format!("{now:020}-{}", job.id).as_str(), job.id.as_str())?;
        }
        tx.commit()?;
        Ok(job)
    }

    pub fn update(&self, id: &str, result: Option<ControlResult>) -> Result<()> {
        let tx = self.0.begin_write()?;
        {
            let mut jobs = tx.open_table(JOBS)?;
            let mut entry: Stored = serde_json::from_slice(
                jobs.get(id)?
                    .ok_or_else(|| anyhow::anyhow!("Missing accepted job"))?
                    .value(),
            )?;
            match result {
                None => entry.job.state = JobState::Running,
                Some(Ok(value)) => {
                    entry.job.state = JobState::Succeeded;
                    entry.job.result = Some(value);
                }
                Some(Err(error)) => {
                    entry.job.state = JobState::Failed;
                    entry.job.error = Some(error);
                }
            }
            if let Some(kind) = notifications::outcome(&entry.job) {
                entry.job.unread = true;
                tx.open_table(UNREAD)?.insert(id, kind)?;
            }
            jobs.insert(id, serde_json::to_vec(&entry)?.as_slice())?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Job> {
        let table = self.0.begin_read()?.open_table(JOBS)?;
        let value = table
            .get(id)?
            .ok_or_else(|| ControlError::new(ErrorCode::NotFound, "Unknown or expired job ID"))?;
        Ok(serde_json::from_slice::<Stored>(value.value())?.job)
    }
}

mod history;
mod notifications;
