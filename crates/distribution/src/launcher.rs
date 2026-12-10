use anyhow::{Result, ensure};
use rl_protocol::*;
use std::{path::Path, process::Command};
pub(crate) fn activation(root: &Path) -> Result<ActivationState> {
    let state: ActivationState =
        serde_json::from_reader(std::fs::File::open(root.join("active.json"))?)?;
    ensure!(
        state.active.len() <= 40
            && state.active.split('.').count() == 3
            && state
                .active
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit())),
        "Invalid active version"
    );
    Ok(state)
}
pub fn bootstrap(root: &Path, invite: Option<&str>) -> Result<()> {
    for _ in 0..4 {
        let state = activation(root)?;
        let mut command = Command::new(
            root.join("versions")
                .join(&state.active)
                .join("rl-launcher.exe"),
        );
        command.arg("--managed").arg("--root").arg(root);
        if let Some(i) = invite {
            command.arg("--invite").arg(i);
        }
        hide(&mut command);
        let status = command.status();
        if status.as_ref().is_ok_and(|s| s.code() == Some(75)) {
            continue;
        }
        if !status.as_ref().is_ok_and(|s| s.success())
            && state.pending_health
            && !rl_platform::observe_game().running
            && crate::switch::recover_from_bootstrap(root, &state.active)?
        {
            continue;
        }
        ensure!(
            status?.success(),
            "The application could not start. Run Repair from the installer."
        );
        return Ok(());
    }
    anyhow::bail!("Repeated update recovery attempts; run Repair")
}
pub fn hide(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let _ = command;
}
