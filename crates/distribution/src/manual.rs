use anyhow::{Context, Result, ensure};
use rl_protocol::{SignedRelease, configured_publisher, verify_release};
use std::{
    io::Read,
    path::Path,
    process::Command,
    time::{Duration, UNIX_EPOCH},
};

pub async fn apply_installed_update(root: &Path) -> Result<String> {
    ensure!(
        root.join("rl-launcher.exe").canonicalize().ok().as_ref()
            == Some(&std::env::current_exe()?.canonicalize()?),
        "Open Network Setup and use the installed protected launcher"
    );
    let state = crate::launcher::activation(root)
        .context("Install game integration before applying an MSI update")?;
    ensure!(
        !state.pending_health,
        "Wait for the active release to finish startup checks"
    );
    ensure_idle()?;
    let publisher = configured_publisher()?.context("Publisher trust is unavailable")?;
    let source = rl_platform::registered_client()?
        .context("Install the new per-user MSI before applying the update")?;
    let envelope = read_envelope(&source)?;
    let manifest = verify_release(
        &envelope,
        &publisher.public_key,
        UNIX_EPOCH.elapsed()?.as_secs(),
        state.highest_sequence,
    )?;
    manifest.require_upgrade_from(&state.active)?;

    let profile = crate::switch::profile(root, &state.active)?;
    let cache = profile.root.join("updates");
    std::fs::create_dir_all(&cache)?;
    rl_maps::reject_reparse(&cache)?;
    let stage = tempfile::Builder::new().prefix("msi-").tempdir_in(&cache)?;
    for file in &manifest.files {
        crate::installation_payload::copy_component(
            &source.join(&file.name),
            &stage.path().join(&file.name),
            Some(file),
        )?;
    }

    ensure_idle()?;
    let owner = crate::switch::reserve(&profile)
        .await?
        .context("Leave the room and finish accepted jobs before applying the update")?;
    rl_platform::DesktopInstance::quit_for_update(
        &profile.key()?,
        &[
            &profile.binary.with_file_name("rl-desktop.exe"),
            &source.join("rl-desktop.exe"),
        ],
    )?;
    let activation = (|| {
        ensure_idle()?;
        ensure!(
            crate::launcher::activation(root)?.active == state.active,
            "The active version changed while preparing the update"
        );
        rl_platform::broker_request(rl_platform::BrokerRequest::ApplyUpdate {
            staging: stage.path().to_string_lossy().into_owned(),
            release: envelope,
        })?;
        Ok::<_, anyhow::Error>(())
    })();
    drop(owner);
    let mut restart = Command::new(root.join("rl-launcher.exe"));
    restart
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    crate::launcher::hide(&mut restart);
    let launched = restart.spawn();
    activation?;
    launched.context("Open RL LAN Companion to complete the startup check")?;
    wait_for_health(root, &manifest.version).await?;
    Ok(manifest.version)
}

fn ensure_idle() -> Result<()> {
    ensure!(
        !rl_platform::observe_game().running,
        "Close Rocket League before applying the update"
    );
    ensure!(
        !rl_platform::machine_root()
            .join("recovery/journal.json")
            .try_exists()?,
        "Restore the original game files before applying the update"
    );
    Ok(())
}

async fn wait_for_health(root: &Path, version: &str) -> Result<()> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(90);
    loop {
        let state = crate::launcher::activation(root)?;
        ensure!(
            state.active == version,
            "Startup failed. The previous healthy version was restored."
        );
        if !state.pending_health {
            return Ok(());
        }
        ensure!(
            tokio::time::Instant::now() < deadline,
            "The update is active and its startup check is still pending"
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

pub(crate) fn read_envelope(source: &Path) -> Result<SignedRelease> {
    let path = source.join("release.json");
    rl_maps::reject_reparse(&path)?;
    // The authenticated broker admits at most 16 KiB for the whole request.
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(16 * 1024)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() < 16 * 1024,
        "Installed release metadata is too large"
    );
    Ok(serde_json::from_slice(&bytes)?)
}
