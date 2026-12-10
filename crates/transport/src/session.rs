use bytes::Bytes;
use iroh::{Endpoint, endpoint::Connection};
use rl_maps::MapCache;
use rl_protocol::{MapManifest, NetworkStats, RoomInvite, RoomState};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub enum SessionCommand {
    Ready(bool),
    Kick { endpoint: String, ban: bool },
    Frame(Bytes),
}
#[derive(Clone, Debug)]
pub enum SessionEvent {
    State(RoomState),
    MapReady(MapManifest),
    Progress(f32),
    Frame(Bytes),
    Stats(NetworkStats),
    Error(String),
    Closed(String),
}
pub struct SessionHandle {
    pub invite: RoomInvite,
    pub commands: mpsc::Sender<SessionCommand>,
    pub events: mpsc::Receiver<SessionEvent>,
    pub frames: mpsc::Receiver<Bytes>,
    pub cancel: CancellationToken,
}
impl Drop for SessionHandle {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
pub(crate) struct SessionIo {
    pub commands: mpsc::Receiver<SessionCommand>,
    pub events: mpsc::Sender<SessionEvent>,
    pub frames: mpsc::Sender<Bytes>,
    pub cancel: CancellationToken,
}
pub(crate) enum HostEvent {
    Accepted {
        connection: Connection,
        send: iroh::endpoint::SendStream,
        recv: iroh::endpoint::RecvStream,
        name: String,
    },
    Message(String, usize, rl_protocol::PeerControl),
    Gone(String, usize),
    Frame(String, usize, Bytes),
}
pub async fn host_session(
    endpoint: Endpoint,
    cache: MapCache,
    mut state: RoomState,
    relay: Option<String>,
) -> anyhow::Result<SessionHandle> {
    let invite = crate::make_invite(&endpoint, state.id.clone(), relay);
    state.host = endpoint.id().to_string();
    state.members = vec![rl_protocol::Member {
        endpoint: state.host.clone(),
        slot: 0,
        name: state
            .members
            .first()
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "Host".into()),
        ready: false,
    }];
    state.validate()?;
    let (commands, rx) = mpsc::channel(256);
    let (tx, events) = mpsc::channel(256);
    let (frame_tx, frames) = mpsc::channel(256);
    let cancel = CancellationToken::new();
    tokio::spawn(crate::host::run(
        endpoint,
        Arc::new(cache),
        state,
        invite.clone(),
        SessionIo {
            commands: rx,
            events: tx,
            frames: frame_tx,
            cancel: cancel.clone(),
        },
    ));
    Ok(SessionHandle {
        invite,
        commands,
        events,
        frames,
        cancel,
    })
}
pub async fn join_session(
    endpoint: Endpoint,
    cache: MapCache,
    invite: RoomInvite,
    name: String,
) -> anyhow::Result<SessionHandle> {
    let (commands, rx) = mpsc::channel(256);
    let (tx, events) = mpsc::channel(256);
    let (frame_tx, frames) = mpsc::channel(256);
    let cancel = CancellationToken::new();
    let address = invite.clone();
    let stop = cancel.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::client::run(
            endpoint,
            cache,
            address,
            name,
            SessionIo {
                commands: rx,
                events: tx.clone(),
                frames: frame_tx,
                cancel: stop,
            },
        )
        .await
        {
            let _ = tx
                .send(SessionEvent::Closed(format!("Connection ended: {e:#}")))
                .await;
        }
    });
    Ok(SessionHandle {
        invite,
        commands,
        events,
        frames,
        cancel,
    })
}
