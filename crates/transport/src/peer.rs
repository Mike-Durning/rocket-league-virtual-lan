use crate::session::HostEvent;
use crate::{FrameAssembler, fragment_frame};
use anyhow::{Result, ensure};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use rl_protocol::{NetworkStats, PeerControl, read_message, write_message};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub(crate) async fn read_controls(
    mut recv: RecvStream,
    id: String,
    generation: usize,
    tx: mpsc::Sender<HostEvent>,
) {
    while let Ok(message) = read_message::<_, PeerControl>(&mut recv).await {
        if tx
            .send(HostEvent::Message(id.clone(), generation, message))
            .await
            .is_err()
        {
            break;
        }
    }
    let _ = tx.send(HostEvent::Gone(id, generation)).await;
}
pub(crate) fn control_writer(
    mut send: SendStream,
    cancel: CancellationToken,
) -> mpsc::Sender<PeerControl> {
    let _ = send.set_priority(10);
    let (tx, mut rx) = mpsc::channel(32);
    tokio::spawn(async move {
        loop {
            tokio::select! { _ = cancel.cancelled() => break, m = rx.recv() => match m { Some(m) => if write_message(&mut send,&m).await.is_err() { break; }, None => break } }
        }
        let _ = send.finish();
    });
    tx
}
pub(crate) async fn read_frames(connection: Connection, id: String, tx: mpsc::Sender<HostEvent>) {
    let mut a = FrameAssembler::default();
    while let Ok(bytes) = connection.read_datagram().await {
        if let Some(frame) = a.push(&bytes) {
            let _ = tx.try_send(HostEvent::Frame(id.clone(), connection.stable_id(), frame));
        }
    }
}
pub(crate) fn send_frame(connection: &Connection, sequence: u32, frame: &[u8]) -> Result<()> {
    let limit = connection
        .max_datagram_size()
        .ok_or_else(|| anyhow::anyhow!("Peer does not support QUIC datagrams"))?;
    for data in fragment_frame(sequence, frame, limit)? {
        connection.send_datagram(data)?;
    }
    Ok(())
}
pub(crate) async fn accept_hello(
    connection: Connection,
    invite: &rl_protocol::RoomInvite,
) -> Result<(SendStream, RecvStream, String)> {
    let (mut send, mut recv) =
        tokio::time::timeout(std::time::Duration::from_secs(8), connection.accept_bi()).await??;
    let message: PeerControl =
        tokio::time::timeout(std::time::Duration::from_secs(8), read_message(&mut recv)).await??;
    let PeerControl::Hello(hello) = message else {
        anyhow::bail!("Expected room handshake");
    };
    if !hello.version_supported()
        || hello.room_id != invite.room_id
        || !crate::endpoint::constant_secret(&hello.secret, &invite.secret)
    {
        let _ = write_message(
            &mut send,
            &PeerControl::Rejected("Invalid invite or protocol version".into()),
        )
        .await;
        anyhow::bail!("Room admission rejected");
    }
    ensure!(
        !hello.name.trim().is_empty() && hello.name.len() <= 64,
        "Invalid player name"
    );
    Ok((send, recv, hello.name))
}
pub(crate) fn stats(connection: &Connection) -> NetworkStats {
    let paths = connection.paths();
    let mut result = NetworkStats::default();
    let statistics = connection.stats();
    result.packet_loss_percent =
        statistics.lost_packets as f64 / statistics.sent_packets.max(1) as f64 * 100.;
    if let Some(path) = paths.iter().find(|p| p.is_selected()) {
        result.direct = path.is_ip();
        result.latency_ms = path.rtt().as_secs_f64() * 1000.0;
    }
    result
}
