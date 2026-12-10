use crate::fanout::Events;
use rl_platform::EngineProfile;
use rl_protocol::{AppCommand, ControlError, ControlResult, ErrorCode};
use std::future::Future;
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

type Reply = watch::Receiver<Option<ControlResult>>;

#[derive(Default)]
pub(crate) struct Startup {
    pending: Mutex<Option<Reply>>,
}

impl Startup {
    pub async fn start(&self, profile: &EngineProfile, events: &Events, id: Uuid) -> ControlResult {
        let reply = self
            .subscribe(launch(profile.clone(), events.clone(), id))
            .await;
        outcome(reply).await
    }

    async fn subscribe(
        &self,
        operation: impl Future<Output = ControlResult> + Send + 'static,
    ) -> Reply {
        let mut pending = self.pending.lock().await;
        if let Some(active) = &*pending
            && active.has_changed().is_ok()
            && active.borrow().is_none()
        {
            return active.clone();
        }
        let (done, reply) = watch::channel(None);
        *pending = Some(reply.clone());
        // The host owns startup even if the tab which requested it disconnects.
        tokio::spawn(async move {
            done.send_replace(Some(operation.await));
        });
        reply
    }
}

async fn outcome(mut reply: Reply) -> ControlResult {
    let completed = reply.wait_for(Option::is_some).await.map_err(|_| {
        ControlError::new(
            ErrorCode::Internal,
            "Browser startup task ended before reporting readiness",
        )
    })?;
    completed.as_ref().expect("waited for a result").clone()
}

async fn launch(profile: EngineProfile, events: Events, id: Uuid) -> ControlResult {
    #[cfg(windows)]
    let prior = profile.call(AppCommand::Status, Uuid::new_v4()).await?;
    let started = profile.call(AppCommand::Start, id).await?;
    events.wake();
    #[cfg(windows)]
    {
        let apply_start_mode = prior["draining"] == true || prior["pid"] != started["pid"];
        crate::desktop::ensure_shell(&profile, apply_start_mode)
            .await
            .map_err(|e| {
                ControlError::new(
                    ErrorCode::Internal,
                    format!("Engine started. Desktop shell startup failed: {e:#}"),
                )
            })?;
    }
    Ok(started)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn concurrent_tabs_share_failure_after_disconnect_and_a_later_start_retries() {
        let startup = Startup::default();
        let (finish, ready) = tokio::sync::oneshot::channel();
        let first = startup.subscribe(async move { ready.await.unwrap() }).await;
        drop(first);
        let second = startup
            .subscribe(async { panic!("duplicated pending startup") })
            .await;
        let third = startup
            .subscribe(async { panic!("duplicated pending startup") })
            .await;
        finish
            .send(Err(ControlError::new(
                ErrorCode::Internal,
                "shell startup failed",
            )))
            .unwrap();
        for reply in [second, third] {
            let error = outcome(reply).await.unwrap_err();
            assert_eq!(error.code, ErrorCode::Internal);
            assert_eq!(error.message, "shell startup failed");
        }

        let recovered = serde_json::json!({"running": true});
        let retry = startup
            .subscribe(std::future::ready(Ok(recovered.clone())))
            .await;
        assert_eq!(outcome(retry).await.unwrap(), recovered);
    }
}
