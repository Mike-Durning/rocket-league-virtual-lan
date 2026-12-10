use crate::{FrameAssembler, allowed_frame, peer::*, room_octet, session::*};
use anyhow::{Result, ensure};
use iroh::{Endpoint, EndpointAddr};
use rl_maps::MapCache;
use rl_protocol::*;
use tokio::sync::mpsc;
pub(crate) async fn run(
    endpoint: Endpoint,
    cache: MapCache,
    invite: RoomInvite,
    name: String,
    io: SessionIo,
) -> Result<()> {
    let SessionIo {
        mut commands,
        events,
        frames: frame_tx,
        cancel,
    } = io;
    invite.validate()?;
    let mut addr = EndpointAddr::new(invite.endpoint.parse()?);
    for ip in &invite.addresses {
        addr = addr.with_ip_addr(*ip);
    }
    if let Some(url) = &invite.relay_url {
        addr = addr.with_relay_url(url.parse()?);
    }
    let connection = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        endpoint.connect(addr, crate::endpoint::ALPN),
    )
    .await??;
    let (mut send, mut recv) = connection.open_bi().await?;
    write_message(
        &mut send,
        &PeerControl::Hello(PeerHello {
            version: PROTOCOL_VERSION,
            room_id: invite.room_id.clone(),
            secret: invite.secret.clone(),
            name,
        }),
    )
    .await?;
    let first: PeerControl =
        tokio::time::timeout(std::time::Duration::from_secs(15), read_message(&mut recv)).await??;
    let mut state = match first {
        PeerControl::Welcome(s) => s,
        PeerControl::Rejected(e) => anyhow::bail!(e),
        _ => anyhow::bail!("Unexpected handshake response"),
    };
    ensure!(
        state.id == invite.room_id && state.host == invite.endpoint,
        "Host identity mismatch"
    );
    state.validate()?;
    let slot = state
        .members
        .iter()
        .find(|m| m.endpoint == endpoint.id().to_string())
        .ok_or_else(|| anyhow::anyhow!("Missing membership"))?
        .slot;
    ensure!(slot > 0 && slot < 8, "Invalid member slot");
    events.send(SessionEvent::State(state.clone())).await?;
    if let Some(manifest) = state.map.clone() {
        let c = connection.clone();
        let tx = events.clone();
        let stop = cancel.child_token();
        tokio::spawn(async move {
            if let Err(e) = crate::assets::synchronize(c, cache, manifest, tx.clone(), stop).await {
                let _ = tx
                    .send(SessionEvent::Error(format!(
                        "Map synchronization failed: {e:#}"
                    )))
                    .await;
            }
        });
    }
    let (control_tx, mut control_rx) = mpsc::channel(32);
    tokio::spawn(async move {
        loop {
            let result = read_message::<_, PeerControl>(&mut recv).await;
            if control_tx.send(result).await.is_err() {
                break;
            }
        }
    });
    let mut assembler = FrameAssembler::default();
    let mut sequence = 0u32;
    let mut traffic = NetworkStats::default();
    let octet = room_octet(&state.id);
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(500));
    loop {
        tokio::select! {
            _=cancel.cancelled()=>break,
            Some(message)=control_rx.recv()=>match message?{
                PeerControl::State(s)=>{s.validate()?;ensure!(s.id==state.id && s.host==state.host && s.members.len()<=8,"Invalid room update");state=s;let _=events.try_send(SessionEvent::State(state.clone()));},
                PeerControl::Rejected(e)=>anyhow::bail!(e),_=>{},
            },
            datagram=connection.read_datagram()=>{if let Some(frame)=assembler.push(&datagram?){if state.members.iter().any(|m|allowed_frame(&frame,octet,m.slot)){traffic.received_frames+=1;traffic.bytes_received+=frame.len() as u64;let _=frame_tx.try_send(frame);}else{traffic.dropped_frames+=1;}}},
            Some(command)=commands.recv()=>match command{
                SessionCommand::Ready(ready)=>write_message(&mut send,&PeerControl::Ready(ready)).await?,
                SessionCommand::Frame(frame)=>{if allowed_frame(&frame,octet,slot){sequence=sequence.wrapping_add(1);if send_frame(&connection,sequence,&frame).is_err(){traffic.dropped_frames+=1;}traffic.sent_frames+=1;traffic.bytes_sent+=frame.len() as u64;}},
                SessionCommand::Kick{..}=>{},
            },
            _=tick.tick()=>{let s=stats(&connection);traffic.direct=s.direct;traffic.latency_ms=s.latency_ms;traffic.packet_loss_percent=s.packet_loss_percent;traffic.dropped_frames+=assembler.dropped;assembler.dropped=0;let _=events.try_send(SessionEvent::Stats(traffic.clone()));},
        }
    }
    connection.close(0u32.into(), b"Leaving room");
    endpoint.close().await;
    Ok(())
}
