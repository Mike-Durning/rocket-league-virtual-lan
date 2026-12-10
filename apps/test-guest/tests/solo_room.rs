use anyhow::{Context, Result, ensure};
use rl_maps::MapCache;
use rl_protocol::{GameSettings, RoomState};
use rl_transport::{SessionEvent, create_endpoint, host_session};
use std::{
    net::SocketAddr,
    process::{Output, Stdio},
    time::Duration,
};
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

async fn guest(invite: &str) -> Result<Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rl-test-guest"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut input = child.stdin.take().context("Missing guest stdin")?;
    input.write_all(invite.as_bytes()).await?;
    drop(input);
    Ok(timeout(Duration::from_secs(50), child.wait_with_output()).await??)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn standalone_guest_syncs_and_rejoins_after_leaving() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("Solo Map");
    std::fs::create_dir(&source)?;
    std::fs::write(source.join("Map.udk"), vec![17; 256 * 1024])?;
    std::fs::write(source.join("Texture.upk"), vec![33; 128 * 1024])?;
    let cache = MapCache::new(directory.path().join("host"))?;
    let map = cache.import(&source, None)?;
    let endpoint = create_endpoint(rand::random(), None).await?;
    let port = endpoint
        .bound_sockets()
        .iter()
        .find(|addr| addr.is_ipv4())
        .context("Missing IPv4 socket")?
        .port();
    let state = RoomState {
        id: uuid::Uuid::new_v4().to_string(),
        name: "Single-PC test".into(),
        host: String::new(),
        members: vec![],
        map: Some(map.clone()),
        settings: GameSettings::default(),
        revision: 1,
    };
    let mut host = host_session(endpoint, cache, state, None).await?;
    let mut invite = host.invite.clone();
    invite.addresses = vec![SocketAddr::from(([127, 0, 0, 1], port))];
    let mut invalid = invite.clone();
    invalid.secret = "0".repeat(64);
    let rejected = guest(&invalid.encode()?).await?;
    ensure!(
        !rejected.status.success() && !rejected.stdout.windows(4).any(|s| s == b"PASS"),
        "Rejected invite passed"
    );

    let encoded = invite.encode()?;
    let result = guest(&encoded).await?;
    ensure!(
        result.status.success(),
        "Guest failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report = String::from_utf8(result.stdout)?;
    ensure!(
        report.contains("PASS") && report.matches(&map.id).count() == 2,
        "Missing verified map IDs"
    );
    ensure!(
        report.matches("2 files, 393216 bytes").count() == 2,
        "Incomplete map report"
    );
    ensure!(
        !report.contains(&encoded) && !report.contains(&invite.secret),
        "Invite leaked"
    );

    let mut membership = Vec::new();
    timeout(Duration::from_secs(5), async {
        while membership.len() < 5 {
            if let SessionEvent::State(room) = host.events.recv().await.context("Host closed")? {
                let guest = room
                    .members
                    .iter()
                    .find(|m| m.name == "Test Guest")
                    .map(|m| &m.endpoint)
                    .cloned();
                if membership.last() != Some(&guest) {
                    membership.push(guest);
                }
            }
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    ensure!(membership[0].is_none() && membership[1].is_some() && membership[2].is_none());
    ensure!(
        membership[3] == membership[1] && membership[4].is_none(),
        "Wrong rejoin identity or missing departure"
    );
    Ok(())
}
