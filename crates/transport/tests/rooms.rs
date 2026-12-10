mod support;
use anyhow::{Result, ensure};
use rl_maps::MapCache;
use rl_transport::*;
use std::time::Duration;
use support::*;
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn authenticates_and_synchronizes_verified_map() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (dir, _, map, mut host) = fixture().await?;
        let cache = MapCache::new(dir.path().join("guest"))?;
        let mut client = join_session(
            endpoint(2).await?,
            cache.clone(),
            host.invite.clone(),
            "Guest".into(),
        )
        .await?;
        loop {
            match client.events.recv().await {
                Some(SessionEvent::MapReady(received)) => {
                    ensure!(received.id == map.id, "Wrong map synchronized");
                    break;
                }
                Some(SessionEvent::Closed(e) | SessionEvent::Error(e)) => anyhow::bail!(e),
                Some(_) => {}
                None => anyhow::bail!("Session disappeared"),
            }
        }
        cache.verify(&map)?;
        client.commands.send(SessionCommand::Ready(true)).await?;
        loop {
            if let Some(SessionEvent::State(s)) = host.events.recv().await
                && s.members.len() == 2
                && s.members[1].ready
            {
                break;
            }
        }
        host.cancel.cancel();
        loop {
            if let Some(SessionEvent::Closed(_)) = client.events.recv().await {
                break;
            }
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    Ok(())
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rejects_wrong_invite_secret() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(15), async {
        let (dir, _, _, host) = fixture().await?;
        let mut invitation = host.invite.clone();
        invitation.secret = "0".repeat(64);
        let mut guest = join_session(
            endpoint(3).await?,
            MapCache::new(dir.path().join("guest"))?,
            invitation,
            "Guest".into(),
        )
        .await?;
        loop {
            match guest.events.recv().await {
                Some(SessionEvent::State(_) | SessionEvent::MapReady(_)) => {
                    anyhow::bail!("Unauthenticated admission succeeded")
                }
                Some(SessionEvent::Closed(_)) => break,
                Some(_) => {}
                None => break,
            }
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn repeated_rejoins_keep_the_current_connection_membership() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (dir, _, _, mut host) = fixture().await?;
        let cache = MapCache::new(dir.path().join("rejoining"))?;
        for attempt in 0..6 {
            let endpoint = endpoint(12).await?;
            let identity = endpoint.id().to_string();
            let mut guest = join_session(
                endpoint,
                cache.clone(),
                host.invite.clone(),
                format!("Rejoin {attempt}"),
            )
            .await?;
            loop {
                match guest.events.recv().await {
                    Some(SessionEvent::MapReady(_)) => break,
                    Some(SessionEvent::Closed(e) | SessionEvent::Error(e)) => anyhow::bail!(e),
                    Some(_) => {}
                    None => anyhow::bail!("Guest ended"),
                }
            }
            guest.commands.send(SessionCommand::Ready(true)).await?;
            loop {
                if let Some(SessionEvent::State(s)) = host.events.recv().await
                    && s.members.len() == 2
                    && s.members[1].name == format!("Rejoin {attempt}")
                    && s.members[1].ready
                {
                    break;
                }
            }
            host.commands
                .send(SessionCommand::Kick {
                    endpoint: identity,
                    ban: false,
                })
                .await?;
            while !matches!(
                guest.events.recv().await,
                Some(SessionEvent::Closed(_)) | None
            ) {}
        }
        host.cancel.cancel();
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    Ok(())
}
