use anyhow::{Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub(super) fn build(root: &Path, local: &Path) -> Result<PathBuf> {
    let dir = local.join("runs");
    fs::create_dir_all(&dir)?;
    let mut cargo = Command::new("cargo");
    cargo.current_dir(root).args(["build", "--locked"]);
    for app in [
        "rl-preview",
        "rl-desktop",
        "rl-cli",
        "rl-engine-worker",
        "rl-setup",
    ] {
        cargo.args(["-p", app]);
    }
    let log = fs::File::create(local.join("build.log"))?;
    let status = cargo.stdout(log.try_clone()?).stderr(log).status()?;
    ensure!(
        status.success(),
        "Native build failed. See {}",
        local.join("build.log").display()
    );
    let bundle = crate::web::build(root, false, true)?;
    let built = crate::build_paths::target(root)?.join("debug");
    let gen_dir = tempfile::Builder::new().prefix("set-").tempdir_in(&dir)?;
    for name in [
        "rl-preview",
        "rl-desktop",
        "rl-cli",
        "rl-engine",
        "rl-setup",
    ] {
        let executable = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        fs::copy(built.join(&executable), gen_dir.path().join(executable))?;
    }
    rl_maps::reject_reparse(&bundle)?;
    ensure!(
        bundle.starts_with(local.join("bundles")),
        "Unexpected Web bundle location"
    );
    fs::rename(bundle, gen_dir.path().join("web"))?;
    let verify = tempfile::tempdir_in(local)?;
    let cli = gen_dir
        .path()
        .join(format!("rl-cli{}", std::env::consts::EXE_SUFFIX));
    let probe = |op: &str| -> Result<serde_json::Value> {
        let output = Command::new(&cli)
            .arg("--profile")
            .arg(verify.path())
            .arg(op)
            .output()?;
        ensure!(
            output.status.success(),
            "Candidate engine {op} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(serde_json::from_slice(&output.stdout)?)
    };
    let started = probe("start")?;
    let stopped = probe("shutdown")?;
    ensure!(
        started["api_version"] == rl_protocol::CONTROL_VERSION && stopped["draining"] == true,
        "Candidate control API mismatch"
    );
    let end = Instant::now() + Duration::from_secs(12);
    while probe("status")?["running"] == true {
        ensure!(Instant::now() < end, "Candidate engine did not stop");
        std::thread::sleep(Duration::from_millis(80));
    }
    Ok(gen_dir.keep())
}
