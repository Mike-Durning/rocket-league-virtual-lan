use crate::{allowed_frame, peer::*, room_octet, session::*};
use iroh::{Endpoint, endpoint::Connection};
use rl_maps::MapCache;
use rl_protocol::*;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use tokio::sync::mpsc;

pub(crate) async fn run(
    endpoint: Endpoint,
    cache: Arc<MapCache>,
    mut state: RoomState,
    invite: RoomInvite,
    io: SessionIo,
) {
    let SessionIo {
        mut commands,
        events,
        frames: frame_tx,
        cancel,
    } = io;
    let (tx, mut rx) = mpsc::channel(256);
    let mut peers: HashMap<String, (Connection, mpsc::Sender<PeerControl>)> = HashMap::new();
    let mut banned = HashSet::new();
    let mut sequence = 0u32;
    let octet = room_octet(&state.id);
    let mut traffic = NetworkStats::default();
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(500));
    let admissions = Arc::new(tokio::sync::Semaphore::new(16));
    let _ = events.send(SessionEvent::State(state.clone())).await;
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else { break; }; let Ok(permit) = admissions.clone().try_acquire_owned() else { incoming.refuse(); continue; };
                let invitation = invite.clone(); let sender = tx.clone();
                tokio::spawn(async move { let _permit = permit; if let Ok(Ok(c)) = tokio::time::timeout(std::time::Duration::from_secs(8), incoming).await { match accept_hello(c.clone(),&invitation).await { Ok((send,recv,name)) => { let _ = sender.send(HostEvent::Accepted { connection:c, send, recv, name }).await; }, Err(_) => c.close(1u32.into(),b"admission rejected") } } });
            },
            Some(event) = rx.recv() => {
                match event {
                    HostEvent::Accepted { connection, send, recv, name } => {
                        let id = connection.remote_id().to_string();
                        if peers.contains_key(&id) || banned.contains(&id) || state.members.len() >= MAX_PLAYERS { connection.close(1u32.into(),b"Room full or identity rejected"); continue; }
                        let slot = (1..MAX_PLAYERS as u8).find(|s| !state.members.iter().any(|m| m.slot == *s)).unwrap();
                        let writer = control_writer(send,cancel.child_token());
                        state.members.push(Member { endpoint:id.clone(), slot, name, ready:false }); state.revision += 1;
                        let _ = writer.try_send(PeerControl::Welcome(state.clone()));
                        tokio::spawn(read_controls(recv,id.clone(),connection.stable_id(),tx.clone())); tokio::spawn(read_frames(connection.clone(),id.clone(),tx.clone()));
                        crate::assets::serve(connection.clone(),cache.clone(),state.map.clone(),cancel.child_token());
                        peers.insert(id,(connection,writer));
                    },
                    HostEvent::Message(id,generation,PeerControl::Ready(ready)) => { if peers.get(&id).is_some_and(|(c,_)|c.stable_id()==generation) && let Some(member) = state.members.iter_mut().find(|m| m.endpoint == id) { member.ready=ready; state.revision+=1; } },
                    HostEvent::Gone(id,generation) => { if peers.get(&id).is_none_or(|(c,_)|c.stable_id()!=generation){continue;} peers.remove(&id); state.members.retain(|m| m.endpoint != id); state.revision+=1;for (_,w) in peers.values(){let _=w.try_send(PeerControl::State(state.clone()));}let _=events.try_send(SessionEvent::State(state.clone())); },
                    HostEvent::Frame(id,generation,frame) => {
                        if peers.get(&id).is_none_or(|(c,_)|c.stable_id()!=generation){continue;}
                        if let Some(member) = state.members.iter().find(|m| m.endpoint==id) { if allowed_frame(&frame,octet,member.slot) {
                            traffic.received_frames+=1; traffic.bytes_received+=frame.len() as u64;
                            let _ = frame_tx.try_send(frame.clone()); sequence=sequence.wrapping_add(1);
                            for (peer,(c,_)) in &peers { if *peer != id { let _ = send_frame(c,sequence,&frame); } }
                        } else { traffic.dropped_frames+=1; } } continue;
                    },
                    HostEvent::Message(_,_,_) => continue,
                }
                for (_,w) in peers.values() { if w.try_send(PeerControl::State(state.clone())).is_err() { /* peer timeout/close will remove stalled connections */ } }
                let _ = events.try_send(SessionEvent::State(state.clone()));
            },
            Some(command) = commands.recv() => match command {
                SessionCommand::Frame(frame) => { if allowed_frame(&frame,octet,0) { sequence=sequence.wrapping_add(1); for (c,_) in peers.values() { if send_frame(c,sequence,&frame).is_err() { traffic.dropped_frames+=1; } } traffic.sent_frames+=1; traffic.bytes_sent+=frame.len() as u64; } },
                SessionCommand::Ready(ready) => { state.members[0].ready=ready; state.revision+=1; for (_,w) in peers.values() { let _ = w.try_send(PeerControl::State(state.clone())); } let _ = events.try_send(SessionEvent::State(state.clone())); },
                SessionCommand::Kick { endpoint:id, ban } => { if !peers.contains_key(&id){continue;}
                    if ban {if banned.len()>=1024{let _=events.try_send(SessionEvent::Error("Room ban limit reached; create a new room".into()));continue;} banned.insert(id.clone()); }
                    if let Some((c,_)) = peers.remove(&id) { c.close(2u32.into(),b"Removed by host"); } state.members.retain(|m| m.endpoint != id); state.revision+=1;for (_,w) in peers.values(){let _=w.try_send(PeerControl::State(state.clone()));}let _=events.try_send(SessionEvent::State(state.clone())); },
            },
            _ = tick.tick() => { if let Some((c,_)) = peers.values().next() { let s=stats(c); traffic.direct=s.direct; traffic.latency_ms=s.latency_ms;traffic.packet_loss_percent=s.packet_loss_percent; } let _=events.try_send(SessionEvent::Stats(traffic.clone())); },
        }
    }
    for (c, _) in peers.values() {
        c.close(0u32.into(), b"Host ended room");
    }
    endpoint.close().await;
    let _ = events.try_send(SessionEvent::Closed("Room ended".into()));
}
