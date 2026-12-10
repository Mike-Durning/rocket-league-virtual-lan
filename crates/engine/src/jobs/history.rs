use super::{JOBS, JobStore, ORDER, Stored};
use anyhow::{Context, Result, ensure};
use redb::{ReadableDatabase, ReadableTable};
use rl_protocol::{ControlError, ErrorCode, JobPage};

const PAGE_SIZE: usize = 32;

impl JobStore {
    pub fn page(&self, cursor: Option<&str>) -> Result<JobPage> {
        let read = self.0.begin_read()?;
        let jobs = read.open_table(JOBS)?;
        let order = read.open_table(ORDER)?;
        let range = match cursor {
            None => order.iter()?,
            Some(cursor) => {
                ensure!(
                    valid_cursor(cursor),
                    ControlError::new(
                        ErrorCode::Invalid,
                        "Pass next_cursor from a list_jobs result"
                    )
                );
                order.range(..=cursor)?
            }
        };
        let mut page = JobPage::default();
        for entry in range.rev() {
            let (key, id) = entry?;
            // Resume at the first unseen key. Newer inserts or expiry of this
            // row cannot shift the boundary as they would with a row offset.
            if page.jobs.len() == PAGE_SIZE {
                page.next_cursor = Some(key.value().to_owned());
                break;
            }
            let bytes = jobs.get(id.value())?.context("Missing indexed job")?;
            let mut row: Stored = serde_json::from_slice(bytes.value())?;
            row.job.result = None;
            page.jobs.push(row.job);
        }
        Ok(page)
    }
}

fn valid_cursor(cursor: &str) -> bool {
    let Some((time, id)) = cursor.split_once('-') else {
        return false;
    };
    time.len() == 20
        && time.bytes().all(|byte| byte.is_ascii_digit())
        && id.len() == 36
        && uuid::Uuid::parse_str(id).is_ok()
}
