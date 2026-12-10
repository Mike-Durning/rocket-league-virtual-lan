use anyhow::{Context, Result, ensure};
use rl_platform::{DesktopInstance, DesktopSignal, EngineProfile};
use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub(crate) async fn ensure_shell(profile: &EngineProfile, apply_start_mode: bool) -> Result<()> {
    let profile = profile.clone();
    tokio::task::spawn_blocking(move || {
        let (signal, flag) = if apply_start_mode {
            (DesktopSignal::BrowserStart, "--browser-start")
        } else {
            (DesktopSignal::EnsureRunning, "--ensure-shell")
        };
        if DesktopInstance::notify(&profile.key()?, signal)? {
            return Ok(());
        }

        // A new shell signals after the tray is ready or the graphics child paints,
        // according to this profile's saved startup mode.
        let scratch = tempfile::tempdir_in(&profile.root)?;
        let ready = scratch.path().join("ready");
        let mut shell = Command::new(profile.binary.with_file_name("rl-desktop.exe"))
            .arg(flag)
            .arg("--profile")
            .arg(&profile.root)
            .arg("--health-file")
            .arg(&ready)
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Could not launch the desktop shell")?;
        let deadline = Instant::now() + Duration::from_secs(40);
        while !ready.try_exists()? {
            if let Some(status) = shell.try_wait()? {
                // The singleton forwards the signal if another client won this race.
                ensure!(
                    status.code() == Some(76),
                    "Desktop shell exited before startup ({status})"
                );
                return Ok(());
            }
            ensure!(Instant::now() < deadline, "Desktop shell startup timed out");
            std::thread::sleep(Duration::from_millis(40));
        }
        Ok(())
    })
    .await?
}
