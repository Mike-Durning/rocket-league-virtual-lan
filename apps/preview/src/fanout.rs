use anyhow::{Result, ensure};
use axum::body::Body;
use bytes::Bytes;
use futures_util::stream;
use rl_platform::EngineProfile;
use rl_protocol::{
    CONTROL_VERSION, ControlError, ControlReply, ErrorCode, MAX_SNAPSHOT_BYTES, read_bounded,
};
use std::{
    convert::Infallible,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Notify, Semaphore, watch};

#[derive(Clone)]
pub(crate) struct Events(Arc<Shared>);
struct Shared {
    latest: watch::Sender<Option<Event>>,
    wake: Notify,
    readers: Arc<Semaphore>,
    opened: AtomicU64,
}
#[derive(PartialEq)]
enum Event {
    Snapshot(Bytes),
    Stopped,
    Unavailable,
}
impl Event {
    fn bytes(&self) -> Bytes {
        match self {
            Self::Snapshot(bytes) => bytes.clone(),
            Self::Stopped => Bytes::from_static(b"{\"kind\":\"stopped\"}\n"),
            Self::Unavailable => Bytes::from_static(b"{\"kind\":\"unavailable\"}\n"),
        }
    }
}
impl Events {
    pub fn new(profile: EngineProfile) -> Self {
        let (latest, _) = watch::channel(None);
        let events = Self(Arc::new(Shared {
            latest,
            wake: Notify::new(),
            readers: Arc::new(Semaphore::new(24)),
            opened: AtomicU64::new(0),
        }));
        tokio::spawn(events.clone().listen(profile));
        events
    }
    pub fn wake(&self) {
        self.0.wake.notify_one()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({
            "readers": self.0.latest.receiver_count(),
            "upstream_connected": self.connected(),
            "upstream_sessions": self.0.opened.load(Ordering::Relaxed),
        })
    }
    fn connected(&self) -> bool {
        matches!(*self.0.latest.borrow(), Some(Event::Snapshot(_)))
    }
    pub fn reader(&self) -> Option<Body> {
        let permit = self.0.readers.clone().try_acquire_owned().ok()?;
        let reader = self.0.latest.subscribe();
        // A stopped or disconnected profile may have started while nobody was
        // observing it. The listener verifies it passively before serving it.
        self.0.latest.send_if_modified(|latest| {
            if matches!(latest, Some(Event::Stopped | Event::Unavailable)) {
                *latest = None;
                return true;
            }
            false
        });
        self.wake();
        Some(Body::from_stream(stream::unfold(
            (reader, permit, true),
            |(mut reader, permit, first)| async move {
                if !first && reader.changed().await.is_err() {
                    return None;
                }
                let bytes = reader
                    .wait_for(Option::is_some)
                    .await
                    .ok()?
                    .as_ref()?
                    .bytes();
                Some((Ok::<Bytes, Infallible>(bytes), (reader, permit, false)))
            },
        )))
    }
    async fn listen(self, profile: EngineProfile) {
        loop {
            if self.0.latest.receiver_count() == 0 {
                self.0.latest.send_replace(None);
                self.0.wake.notified().await;
                continue;
            }
            let result = self.follow(&profile).await;
            let had_snapshot = self.connected();
            let next = result
                .err()
                .map(|error| match error.downcast_ref::<ControlError>() {
                    Some(e) if e.code == ErrorCode::Stopped => Event::Stopped,
                    _ => Event::Unavailable,
                });
            self.0.latest.send_if_modified(|latest| {
                if *latest == next {
                    return false;
                }
                *latest = next;
                true
            });
            if !had_snapshot && self.0.latest.receiver_count() > 0 {
                tokio::select! {_=self.0.wake.notified()=>(),_=tokio::time::sleep(Duration::from_secs(2))=>(),_=self.0.latest.closed()=>()}
            }
        }
    }

    async fn follow(&self, profile: &EngineProfile) -> Result<()> {
        let mut channel = profile.subscribe().await?;
        let mut first = true;
        loop {
            let reply: ControlReply = tokio::select! {
                _ = self.0.latest.closed() => return Ok(()),
                reply = read_bounded(&mut channel, MAX_SNAPSHOT_BYTES) => reply?,
            };
            ensure!(
                reply.version == CONTROL_VERSION,
                "Incompatible engine event stream"
            );
            let view = reply.result?;
            let mut bytes =
                serde_json::to_vec(&serde_json::json!({"kind":"snapshot","view":view}))?;
            bytes.push(b'\n');
            if first {
                self.0.opened.fetch_add(1, Ordering::Relaxed);
                first = false;
            }
            self.0
                .latest
                .send_replace(Some(Event::Snapshot(bytes.into())));
        }
    }
}
