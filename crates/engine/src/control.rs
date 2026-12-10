//! Single admission boundary for all profile clients. Read queries bypass job execution.
use crate::{activity::Activity, jobs::JobStore};
use anyhow::Result;
use rl_maps::MapCache;
use rl_protocol::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, watch};

pub(crate) struct Work {
    pub id: String,
    pub command: AppCommand,
    pub generation: u64,
}
pub(crate) struct Access {
    pub jobs: Arc<JobStore>,
    pub views: watch::Receiver<AppSnapshot>,
    pub stopped: watch::Sender<bool>,
    pub cancel: watch::Sender<u64>,
    pub cache: MapCache,
    pub profile: String,
    pub serial: mpsc::Sender<Work>,
    pub bulk: mpsc::Sender<Work>,
    pub admission: Mutex<()>,
    pub activity: Activity,
    pub notices: watch::Sender<u64>,
}

pub(crate) fn error(e: anyhow::Error) -> ControlError {
    e.downcast_ref::<ControlError>()
        .cloned()
        .unwrap_or_else(|| ControlError::new(ErrorCode::Invalid, format!("{e:#}")))
}
fn busy() -> ControlError {
    ControlError::new(
        ErrorCode::Busy,
        "The engine work queue is full. Retry with the same request ID.",
    )
}

impl Access {
    pub async fn call(self: &Arc<Self>, request: ControlRequest) -> ControlResult {
        if request.version != CONTROL_VERSION {
            return Err(ControlError::new(
                ErrorCode::Incompatible,
                "Incompatible local application API",
            ));
        }
        let this = self.clone();
        tokio::task::spawn_blocking(move || this.dispatch(request))
            .await
            .map_err(|e| ControlError::new(ErrorCode::Internal, e.to_string()))?
            .map_err(error)
    }

    fn dispatch(&self, request: ControlRequest) -> Result<Value> {
        match &request.command {
            AppCommand::Start | AppCommand::Status => {
                let view = self.views.borrow();
                return Ok(
                    json!({"running":true, "draining":*self.stopped.borrow(), "pid":std::process::id(),
                    "api_version":CONTROL_VERSION, "profile":self.profile, "identity":view.identity,
                    "room":view.room.as_ref().map(|r| &r.name), "revision":view.revision,
                    "available_command_slots":self.serial.capacity(),"available_import_slots":self.bulk.capacity()}),
                );
            }
            AppCommand::GetSettings => {
                return Ok(serde_json::to_value(&self.views.borrow().settings)?);
            }
            AppCommand::Snapshot => return Ok(serde_json::to_value(&*self.views.borrow())?),
            AppCommand::GetJob { id } => return Ok(serde_json::to_value(self.jobs.get(id)?)?),
            AppCommand::ListJobs { cursor } => {
                return Ok(serde_json::to_value(self.jobs.page(cursor.as_deref())?)?);
            }
            AppCommand::InspectDraft { id } => {
                return Ok(serde_json::to_value(self.cache.inspect_draft(id)?)?);
            }
            _ => {}
        }
        let _admission = self
            .admission
            .lock()
            .map_err(|_| anyhow::anyhow!("Engine admission lock poisoned"))?;
        if matches!(
            request.command,
            AppCommand::StopForUpdate | AppCommand::Shutdown
        ) {
            if matches!(request.command, AppCommand::StopForUpdate) {
                anyhow::ensure!(
                    !self.activity.has_jobs() && self.views.borrow().room.is_none(),
                    ControlError::new(
                        ErrorCode::Busy,
                        "An active room or accepted job defers the update"
                    )
                );
            }
            self.stopped.send_replace(true);
            return Ok(json!({"draining":true}));
        }
        let arguments = serde_json::to_value(&request.command)?;
        let fingerprint = hex::encode(Sha256::digest(serde_json::to_vec(&arguments)?));
        let request_id = request.request_id.to_string();
        if let Some(job) = self.jobs.existing(&request_id, &fingerprint)? {
            return Ok(json!({"job_id":job.id,"state":job.state}));
        }
        anyhow::ensure!(
            !*self.stopped.borrow(),
            ControlError::new(ErrorCode::Busy, "Engine is draining")
        );
        if let AppCommand::MarkJobRead { id } = &request.command {
            self.jobs.mark_read(id)?;
            self.notices.send_modify(|n| *n = n.wrapping_add(1));
            return Ok(json!({"read":true}));
        }
        let queue = if matches!(
            request.command,
            AppCommand::StageImport { .. } | AppCommand::DownloadMap { .. }
        ) {
            &self.bulk
        } else {
            &self.serial
        };
        let slot = queue.try_reserve().map_err(|_| busy())?;
        let name = arguments["operation"]
            .as_str()
            .expect("tagged command")
            .to_owned();
        let job = self.jobs.accept(request_id, fingerprint, name)?;
        if matches!(request.command, AppCommand::CancelTransfer) {
            self.cancel
                .send_modify(|value| *value = value.wrapping_add(1));
        }
        self.activity.accept_job();
        slot.send(Work {
            id: job.id.clone(),
            command: request.command,
            generation: *self.cancel.borrow(),
        });
        Ok(json!({"job_id":job.id,"state":job.state}))
    }

    pub async fn record(&self, id: &str, result: Option<ControlResult>) -> Result<()> {
        let jobs = self.jobs.clone();
        let id = id.to_owned();
        let terminal = result.is_some();
        tokio::task::spawn_blocking(move || jobs.update(&id, result)).await??;
        if terminal {
            self.activity.finish_job();
            self.notices.send_modify(|n| *n = n.wrapping_add(1));
        }
        Ok(())
    }
}
