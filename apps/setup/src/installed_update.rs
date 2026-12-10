use anyhow::{Context, Result, ensure};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) fn default_payload() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().unwrap_or(Path::new("."));
    if dir.starts_with(rl_platform::installed_root().join("versions")) {
        return rl_platform::registered_client()
            .ok()
            .flatten()
            .unwrap_or_else(|| dir.into());
    }
    dir.into()
}

pub(crate) fn run() -> Result<String> {
    let root = rl_platform::installed_root();
    let launcher = root.join("rl-launcher.exe");
    ensure!(
        root.join("active.json").is_file() && launcher.is_file(),
        "Install game integration before applying an MSI update"
    );
    let mut command = Command::new(launcher);
    command.arg("--apply-installed-update");
    rl_distribution::hide(&mut command);
    let output = command
        .output()
        .context("Could not run the protected launcher")?;
    let status = String::from_utf8_lossy(if output.status.success() {
        &output.stdout
    } else {
        &output.stderr
    });
    ensure!(
        !status.trim().is_empty(),
        "Protected launcher reported {}",
        output.status
    );
    Ok(status.trim().into())
}
