use anyhow::{Context, Result, bail, ensure};
use rl_maps::MapCache;
use rl_protocol::{MapManifest, RoomInvite};
use rl_transport::{SessionEvent, SessionHandle, create_endpoint, join_session};
use std::io::{self, Write};
use std::time::Duration;
use tokio::time::timeout;

const GUEST_NAME: &str = "Test Guest";

pub(crate) struct Visit {
    pub identity: String,
    pub revision: u64,
    pub map_id: String,
}

pub(crate) async fn visit(
    invite: &RoomInvite,
    seed: [u8; 32],
    cache: &MapCache,
    label: &str,
) -> Result<Visit> {
    let endpoint = create_endpoint(seed, invite.relay_url.as_deref()).await?;
    let identity = endpoint.id().to_string();
    let mut guest = join_session(
        endpoint.clone(),
        cache.clone(),
        invite.clone(),
        GUEST_NAME.into(),
    )
    .await?;
    let result = timeout(Duration::from_secs(15 * 60), async {
        let (revision, map) = receive_map(&mut guest, &identity, label).await?;
        let cached = cache.clone();
        let map = tokio::task::spawn_blocking(move || {
            let saved = cached.load(&map.id)?;
            ensure!(
                saved == map,
                "Cached manifest differs from the host manifest"
            );
            cached.verify(&saved)?;
            Ok::<_, anyhow::Error>(saved)
        })
        .await??;
        let bytes: u64 = map.files.iter().map(|f| f.size).sum();
        let files = map.files.len();
        let unit = if files == 1 { "file" } else { "files" };
        writeln!(
            io::stdout(),
            "[{label}] Verified {:?}, {files} {unit}, {bytes} bytes. Map ID {}",
            map.name,
            map.id
        )?;

        // Keep membership visible on the host while continuing to notice a kick or host loss.
        let visible = tokio::time::sleep(Duration::from_secs(4));
        tokio::pin!(visible);
        loop {
            tokio::select! {
                _ = &mut visible => break,
                event = next_event(&mut guest) => { event?; }
            }
        }
        Ok::<_, anyhow::Error>(Visit {
            identity,
            revision,
            map_id: map.id,
        })
    })
    .await
    .context("Timed out waiting for the host or map verification");

    guest.cancel.cancel();
    let closed = timeout(Duration::from_secs(15), async {
        endpoint.close().await;
        while guest.events.recv().await.is_some() {}
    })
    .await
    .context("Timed out disconnecting the guest");
    let result = result??;
    closed?;
    Ok(result)
}

async fn receive_map(
    guest: &mut SessionHandle,
    identity: &str,
    label: &str,
) -> Result<(u64, MapManifest)> {
    let mut admission = None;
    loop {
        match next_event(guest).await? {
            SessionEvent::State(room) if admission.is_none() => {
                let member = room
                    .members
                    .iter()
                    .find(|m| m.endpoint == identity && m.name == GUEST_NAME && m.slot > 0)
                    .context("Host did not list this guest in the room")?;
                let map = room
                    .map
                    .context("The host room has no map to synchronize")?;
                writeln!(
                    io::stdout(),
                    "[{label}] Host admitted Test Guest to {:?} in slot {} (room revision {}).",
                    room.name,
                    member.slot,
                    room.revision
                )?;
                admission = Some((room.revision, map.id));
            }
            SessionEvent::MapReady(map) => {
                let (revision, advertised) =
                    admission.context("Received a map before room admission")?;
                ensure!(
                    map.id == advertised,
                    "Received map differs from the map advertised by the host"
                );
                return Ok((revision, map));
            }
            _ => {}
        }
    }
}

async fn next_event(guest: &mut SessionHandle) -> Result<SessionEvent> {
    match guest.events.recv().await.context("Host connection ended")? {
        SessionEvent::Error(reason) | SessionEvent::Closed(reason) => bail!("{reason}"),
        event => Ok(event),
    }
}
