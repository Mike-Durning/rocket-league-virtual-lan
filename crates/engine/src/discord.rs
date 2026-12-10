use crate::runtime::Engine;
use anyhow::Result;
use tokio::sync::watch;
#[derive(Clone)]
pub(crate) struct Presence {
    pub client_id: String,
    pub activity: Option<serde_json::Value>,
}
impl Engine {
    pub async fn update_presence(&self) -> Result<()> {
        let update = if self.preferences.discord {
            self.server.as_ref().and_then(|s|s.discord_client_id.clone()).map(|client_id|Presence{
                client_id,activity:self.snapshot.room.as_ref().map(|r|serde_json::json!({"details":r.map.as_ref().map(|m|m.name.clone()).unwrap_or(r.name.clone()),"state":"Custom-map LAN room","party":{"id":r.id,"size":[r.members.len(),8]}}))
            })
        } else {
            None
        };
        self.presence.send_replace(update);
        Ok(())
    }
}
pub(crate) fn start() -> watch::Sender<Option<Presence>> {
    let (tx, mut rx) = watch::channel::<Option<Presence>>(None);
    tokio::spawn(async move {
        loop {
            let update = rx.borrow_and_update().clone();
            if let Some(update) = update {
                if let Err(e) = crate::discord_ipc::connected(&mut rx, update).await {
                    tracing::debug!(error=%e,"Discord presence unavailable");
                }
                tokio::select! {_=rx.changed()=>{},_=tokio::time::sleep(std::time::Duration::from_secs(10))=>{}}
            } else if rx.changed().await.is_err() {
                break;
            }
            if rx.has_changed().is_err() {
                break;
            }
        }
    });
    tx
}
