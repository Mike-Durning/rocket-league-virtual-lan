use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize)]
struct Selected {
    bin: PathBuf,
    profile: PathBuf,
    origin: String,
}

pub(super) struct Dev {
    local: PathBuf,
    profile: PathBuf,
    active: Option<PathBuf>,
    host: Option<Child>,
    port: u16,
}
impl Dev {
    pub fn new(local: &Path, port: u16) -> Result<Self> {
        let root = local.canonicalize()?;
        let active = fs::read(root.join("current.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Selected>(&b).ok())
            .and_then(|s| s.bin.canonicalize().ok())
            .filter(|bin| bin.starts_with(root.join("runs")));
        Ok(Self {
            local: root,
            profile: local.join("profile"),
            active,
            host: None,
            port,
        })
    }
    fn exe(bin: &Path, name: &str) -> PathBuf {
        bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }
    fn cli(&self, bin: &Path, op: &str) -> Result<Value> {
        let run = Command::new(Self::exe(bin, "rl-cli"))
            .arg("--profile")
            .arg(&self.profile)
            .arg(op)
            .output()?;
        serde_json::from_slice(&run.stdout).context("Dev CLI returned an unreadable result")
    }
    pub fn promote(&mut self, bin: &Path) -> Result<bool> {
        let previous = self.active.clone();
        if let Some(old) = &previous {
            let status = self.cli(old, "status")?;
            if status["running"] == true {
                let drain = self.cli(old, "stop_for_update")?;
                if drain["error"]["code"] == "busy" {
                    return Ok(false);
                }
                ensure!(
                    drain["draining"] == true,
                    "The previous engine could not drain"
                );
                let end = Instant::now() + Duration::from_secs(15);
                while self.cli(old, "status")?["running"] == true {
                    ensure!(
                        Instant::now() < end,
                        "Waiting for previous Dev engine to stop"
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            let result = Command::new(Self::exe(old, "rl-desktop"))
                .arg("--profile")
                .arg(&self.profile)
                .arg("--exit-shell")
                .status()?;
            ensure!(result.success(), "Previous Dev shell could not be closed");
        }
        if let Some(mut child) = self.host.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        match self.launch(bin) {
            Ok(()) => {
                self.active = Some(bin.to_owned());
                Ok(true)
            }
            Err(e) => {
                if let Some(mut child) = self.host.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                if let Some(old) = previous {
                    self.launch(&old)?;
                }
                Err(e)
            }
        }
    }
    fn launch(&mut self, bin: &Path) -> Result<()> {
        let descriptor = bin.join(format!("preview-{}.json", uuid::Uuid::new_v4()));
        let mut cmd = Command::new(Self::exe(bin, "rl-preview"));
        cmd.arg("--profile")
            .arg(&self.profile)
            .arg("--assets")
            .arg(bin.join("web"))
            .arg("--port")
            .arg(self.port.to_string())
            .arg("--session-file")
            .arg(&descriptor)
            .arg("--pairing-file")
            .arg(self.local.join("review.key"))
            .arg("--follow-parent")
            .stdin(Stdio::piped());
        let mut child = cmd.spawn()?;
        let deadline = Instant::now() + Duration::from_secs(10);
        let session = loop {
            if let Ok(bytes) = fs::read(&descriptor)
                && let Ok(view) = serde_json::from_slice::<Value>(&bytes)
            {
                break view;
            }
            ensure!(
                child.try_wait()?.is_none(),
                "Dev preview failed to bind its selected port"
            );
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                anyhow::bail!("Dev preview readiness timed out");
            }
            std::thread::sleep(Duration::from_millis(80));
        };
        self.host = Some(child);
        let health = bin.join(format!("shell-{}.ready", uuid::Uuid::new_v4()));
        let mut shell = Command::new(Self::exe(bin, "rl-desktop"))
            .arg("--profile")
            .arg(&self.profile)
            .arg("--health-file")
            .arg(&health)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let end = Instant::now() + Duration::from_secs(40);
        while !health.is_file() {
            if let Some(status) = shell.try_wait()? {
                ensure!(
                    status.code() == Some(76) && self.cli(bin, "status")?["running"] == true,
                    "The Dev shell exited before its first usable view ({status})"
                );
                break;
            }
            if Instant::now() >= end {
                let _ = Command::new(Self::exe(bin, "rl-desktop"))
                    .arg("--profile")
                    .arg(&self.profile)
                    .arg("--exit-shell")
                    .status();
                anyhow::bail!("The Dev shell did not report its first usable view");
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        let selected = Selected {
            bin: bin.canonicalize()?,
            profile: self.profile.clone(),
            origin: session["origin"]
                .as_str()
                .context("Missing Dev origin")?
                .into(),
        };
        rl_maps::atomic_json(&self.local.join("current.json"), &selected)?;
        writeln!(
            std::io::stdout().lock(),
            "Dev review {}\nDev binaries {}",
            session["url"].as_str().unwrap_or(""),
            bin.display()
        )?;
        Ok(())
    }
}
impl Drop for Dev {
    fn drop(&mut self) {
        if let Some(child) = &mut self.host {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
