use crate::connection::{EngineConnection, Inbox};
use eframe::egui;
use rl_platform::EngineProfile;
use rl_protocol::*;
use std::{path::PathBuf, time::Duration};
use tokio::{sync::mpsc, task::JoinSet};

pub(crate) fn connect(
    ctx: egui::Context,
    root: Option<PathBuf>,
    drained: std::sync::mpsc::Sender<()>,
) -> EngineConnection {
    let inbox = Inbox::new(ctx);
    let (tx, rx) = mpsc::channel(32);
    let view = inbox.clone();
    std::thread::spawn(move || {
        let run = || -> anyhow::Result<()> {
            let profile = EngineProfile::resolve(root.as_deref())?;
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(client(profile, rx, view.clone()));
            Ok(())
        };
        if let Err(e) = run() {
            view.unavailable(Some(e.to_string()));
        }
        let _ = drained.send(());
    });
    EngineConnection::new(inbox, move |cmd| tx.try_send(cmd).is_ok())
}

async fn client(profile: EngineProfile, mut input: mpsc::Receiver<AppCommand>, inbox: Inbox) {
    let observer = tokio::spawn(observe(profile.clone(), inbox.clone()));
    let mut jobs = JoinSet::new();
    loop {
        tokio::select! {
            _ = jobs.join_next(), if !jobs.is_empty() => (),
            command = input.recv(), if jobs.len() < 16 => {
                let Some(command) = command else { break };
                let response = profile.call(command.clone(), uuid::Uuid::new_v4()).await;
                let id = response.as_ref().ok().and_then(|r|r.get("job_id")?.as_str()).map(str::to_owned);
                inbox.reply(command.clone(), response);
                if let Some(id) = id {
                    jobs.spawn(follow(profile.clone(), command, id, inbox.clone()));
                }
            }
        }
    }
    observer.abort();
}

async fn follow(profile: EngineProfile, command: AppCommand, id: String, inbox: Inbox) {
    loop {
        let reply = profile
            .call(AppCommand::GetJob { id: id.clone() }, uuid::Uuid::new_v4())
            .await;
        let result = match reply.and_then(|v| {
            serde_json::from_value::<Job>(v)
                .map_err(|e| ControlError::new(ErrorCode::Internal, e.to_string()))
        }) {
            Ok(job) => match job.state {
                JobState::Queued | JobState::Running => {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    continue;
                }
                JobState::Succeeded => Ok(job.result.unwrap_or_default()),
                JobState::Failed => Err(job
                    .error
                    .unwrap_or_else(|| ControlError::new(ErrorCode::Internal, "Job failed"))),
            },
            Err(e) => Err(e),
        };
        inbox.reply(command, result);
        break;
    }
}

async fn observe(profile: EngineProfile, inbox: Inbox) {
    let mut last_error = String::new();
    loop {
        let result = async {
            let mut stream = profile.subscribe().await?;
            loop {
                let reply: ControlReply = read_bounded(&mut stream, MAX_SNAPSHOT_BYTES).await?;
                anyhow::ensure!(reply.version == CONTROL_VERSION, "Incompatible engine API");
                inbox.snapshot(serde_json::from_value(reply.result?)?);
                last_error.clear();
            }
            #[allow(unreachable_code)]
            Ok::<(), anyhow::Error>(())
        }
        .await;
        if let Err(e) = result {
            let message = e.to_string();
            if message != last_error {
                let stopped = e
                    .downcast_ref::<ControlError>()
                    .is_some_and(|e| e.code == ErrorCode::Stopped);
                if stopped {
                    inbox.stopped();
                } else {
                    inbox.unavailable(Some(message.clone()));
                }
                last_error = message;
            }
        }
        tokio::time::sleep(Duration::from_millis(650)).await;
    }
}
