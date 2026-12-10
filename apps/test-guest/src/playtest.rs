use crate::visit::visit;
use anyhow::{Result, ensure};
use rl_maps::MapCache;
use rl_protocol::RoomInvite;
use std::io::{self, Write};
use std::time::Duration;

pub(crate) async fn run(invite: RoomInvite) -> Result<()> {
    let directory = tempfile::Builder::new()
        .prefix("rl-test-guest-")
        .tempdir()?;
    let cache = MapCache::new(directory.path().to_path_buf())?;
    let seed = rand::random();

    writeln!(
        io::stdout(),
        "Joining as Test Guest with an empty map cache."
    )?;
    let first = visit(&invite, seed, &cache, "First join").await?;
    writeln!(
        io::stdout(),
        "Disconnected. Rejoining in 3 seconds with the same guest identity."
    )?;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let second = visit(&invite, seed, &cache, "Reconnect").await?;
    ensure!(
        second.identity == first.identity,
        "Guest identity changed on reconnect"
    );
    ensure!(
        second.revision > first.revision,
        "Host did not confirm a new admission"
    );
    ensure!(
        second.map_id == first.map_id,
        "The room map changed between connections"
    );

    directory.close()?;
    writeln!(
        io::stdout(),
        "PASS  Same guest rejoined the room and verified the same map twice. Guest disconnected."
    )?;
    Ok(())
}
