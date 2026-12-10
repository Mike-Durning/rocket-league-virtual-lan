use super::*;

pub(super) fn outcome(job: &Job) -> Option<u8> {
    if matches!(
        job.operation.as_str(),
        "set_placement" | "set_appearance" | "set_engine_options"
    ) {
        return None;
    }
    match job.state {
        JobState::Succeeded => Some(1),
        JobState::Failed => Some(2),
        JobState::Queued | JobState::Running => None,
    }
}

impl JobStore {
    pub fn mark_read(&self, id: &str) -> Result<()> {
        let tx = self.0.begin_write()?;
        {
            let mut jobs = tx.open_table(JOBS)?;
            let mut entry: Stored = serde_json::from_slice(
                jobs.get(id)?
                    .ok_or_else(|| ControlError::new(ErrorCode::NotFound, "Unknown job"))?
                    .value(),
            )?;
            ensure!(
                matches!(entry.job.state, JobState::Succeeded | JobState::Failed),
                ControlError::new(ErrorCode::Conflict, "Job is still active")
            );
            entry.job.unread = false;
            jobs.insert(id, serde_json::to_vec(&entry)?.as_slice())?;
            tx.open_table(UNREAD)?.remove(id)?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn unread(&self, filter: rl_protocol::NoticeFilter) -> Result<usize> {
        use rl_protocol::NoticeFilter::*;
        let read = self.0.begin_read()?;
        let table = read.open_table(UNREAD)?;
        match filter {
            Off => Ok(0),
            All => Ok(table.len()? as usize),
            Completed | Failed => {
                let wanted = if filter == Failed { 2 } else { 1 };
                let mut count = 0;
                for entry in table.iter()? {
                    if entry?.1.value() == wanted {
                        count += 1;
                    }
                }
                Ok(count)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_work_and_settings_follow_the_same_notification_rules_as_live_jobs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.redb");
        let store = JobStore::open(&path).unwrap();
        let setting = store
            .accept("a".into(), "a".into(), "set_appearance".into())
            .unwrap();
        let import = store
            .accept("b".into(), "b".into(), "stage_import".into())
            .unwrap();
        drop(store);
        let restored = JobStore::open(&path).unwrap();
        assert_eq!(restored.get(&setting.id).unwrap().state, JobState::Failed);
        assert!(!restored.get(&setting.id).unwrap().unread);
        assert!(restored.get(&import.id).unwrap().unread);
        assert_eq!(
            restored.unread(rl_protocol::NoticeFilter::Failed).unwrap(),
            1
        );
    }
}
