mod support;
use anyhow::{Result, ensure};
use rl_maps::MapCache;
use rl_transport::*;
use std::time::Duration;
use support::*;
async fn admitted(client: &mut SessionHandle) -> Result<()> {
    loop {
        match client.events.recv().await {
            Some(SessionEvent::MapReady(_)) => return Ok(()),
            Some(SessionEvent::Closed(e) | SessionEvent::Error(e)) => anyhow::bail!(e),
            Some(_) => {}
            None => anyhow::bail!("Peer disappeared"),
        }
    }
}
async fn rejected(client: &mut SessionHandle) -> Result<()> {
    loop {
        match client.events.recv().await {
            Some(SessionEvent::State(_) | SessionEvent::MapReady(_)) => {
                anyhow::bail!("Unexpected admission")
            }
            Some(SessionEvent::Closed(_)) | None => return Ok(()),
            _ => {}
        }
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn eight_players_forward_broadcasts_reject_capacity_and_enforce_bans() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(40), async {
        let (dir, _, _, mut host) = fixture().await?;
        let mut guests = vec![];
        for seed in 2..=8 {
            let mut client = join_session(
                endpoint(seed).await?,
                MapCache::new(dir.path().join(format!("guest-{seed}")))?,
                host.invite.clone(),
                format!("Guest {seed}"),
            )
            .await?;
            admitted(&mut client).await?;
            guests.push(client);
        }
        let final_state = loop {
            if let Some(SessionEvent::State(s)) = host.events.recv().await
                && s.members.len() == 8
            {
                break s;
            }
        };
        ensure!(
            final_state
                .members
                .iter()
                .map(|m| m.slot)
                .collect::<std::collections::HashSet<_>>()
                .len()
                == 8,
            "Slots must be unique"
        );
        let mut extra = join_session(
            endpoint(9).await?,
            MapCache::new(dir.path().join("extra"))?,
            host.invite.clone(),
            "Extra".into(),
        )
        .await?;
        rejected(&mut extra).await?;
        let mut frame = vec![0; 60];
        frame[12..14].copy_from_slice(&[8, 0]);
        frame[14] = 0x45;
        frame[16..18].copy_from_slice(&46u16.to_be_bytes());
        frame[23] = 17;
        frame[26..30].copy_from_slice(&[10, 203, room_octet(&final_state.id), 2]);
        frame[30..34].copy_from_slice(&[255, 255, 255, 255]);
        frame[34..36].copy_from_slice(&7777u16.to_be_bytes());
        frame[36..38].copy_from_slice(&7777u16.to_be_bytes());
        guests[0]
            .commands
            .send(SessionCommand::Frame(frame.clone().into()))
            .await?;
        ensure!(
            host.frames.recv().await.as_deref() == Some(frame.as_slice()),
            "Host did not receive discovery broadcast"
        );
        for guest in guests.iter_mut().skip(1) {
            ensure!(
                guest.frames.recv().await.as_deref() == Some(frame.as_slice()),
                "Guest did not receive broadcast"
            );
        }
        let banned = final_state
            .members
            .iter()
            .find(|m| m.slot == 1)
            .unwrap()
            .endpoint
            .clone();
        host.commands
            .send(SessionCommand::Kick {
                endpoint: banned,
                ban: true,
            })
            .await?;
        while !matches!(
            guests[0].events.recv().await,
            Some(SessionEvent::Closed(_)) | None
        ) {}
        guests.remove(0);
        tokio::time::sleep(Duration::from_millis(100)).await;
        let mut retry = join_session(
            endpoint(2).await?,
            MapCache::new(dir.path().join("retry"))?,
            host.invite.clone(),
            "Banned".into(),
        )
        .await?;
        rejected(&mut retry).await?;
        host.cancel.cancel();
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    Ok(())
}
