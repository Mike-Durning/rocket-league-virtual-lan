use anyhow::{Result, ensure};
use rl_protocol::*;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
type UpdateJob = tokio::task::JoinHandle<Result<(SignedRelease, PathBuf)>>;
pub async fn managed(root: &Path, invite: Option<&str>) -> Result<bool> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let state = crate::launcher::activation(root)?;
    let dir = root.join("versions").join(&state.active);
    let profile = crate::switch::profile(root, &state.active)?;
    let data = &profile.root;
    let health = data.join(format!("health-{}.json", uuid::Uuid::new_v4()));
    let mut command = Command::new(dir.join("rl-desktop.exe"));
    command
        .arg("--profile")
        .arg(data)
        .arg("--health-file")
        .arg(&health)
        .stdin(Stdio::piped());
    if let Some(i) = invite {
        command.arg("--invite").arg(i);
    }
    crate::launcher::hide(&mut command);
    let mut child = command.spawn()?;
    let start = std::time::Instant::now();
    let mut healthy = false;
    let mut job: Option<UpdateJob> = None;
    let mut prepared = None;
    let mut next_check = std::time::Instant::now();
    let mut shutdown_at = None;
    let mut recovery_requested = None;
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
    loop {
        interval.tick().await;
        if state.pending_health
            && crate::launcher::activation(root)?.active != state.active
            && !rl_platform::observe_game().running
            && !data.join("session.active").exists()
        {
            if child.try_wait()?.is_some() {
                let _ = std::fs::remove_file(&health);
                return Ok(true);
            }
            request_idle_exit(&mut child)?;
            continue;
        }
        if !healthy && health.exists() && start.elapsed() >= std::time::Duration::from_secs(15) {
            let version = state.active.clone();
            healthy = !state.pending_health
                || tokio::task::spawn_blocking(move || {
                    rl_platform::broker_request(rl_platform::BrokerRequest::ConfirmHealthy {
                        version,
                    })
                })
                .await?
                .is_ok();
            if healthy {
                let _ = std::fs::remove_file(&health);
            }
        }
        if healthy
            && job.is_none()
            && prepared.is_none()
            && !rl_platform::observe_game().running
            && !data.join("session.active").exists()
            && std::time::Instant::now() >= next_check
        {
            if let Some(publisher) = configured_publisher()?.filter(|p| p.feed_url.is_some()) {
                let cache = data.join("updates");
                let installed = dir.clone();
                let highest = state.highest_sequence;
                let active = state.active.clone();
                job = Some(tokio::spawn(async move {
                    let client = reqwest::Client::builder()
                        .timeout(std::time::Duration::from_secs(60))
                        .https_only(true)
                        .build()?;
                    let (e, m) = crate::fetch_release(&client, &publisher, highest).await?;
                    m.require_upgrade_from(&active)?;
                    let path = crate::stage_release(&client, &m, &cache, &installed).await?;
                    Ok((e, path))
                }));
            }
            next_check = std::time::Instant::now() + std::time::Duration::from_secs(6 * 60 * 60);
        }
        if (rl_platform::observe_game().running || data.join("session.active").exists())
            && let Some(job) = job.take()
        {
            job.abort();
            next_check = std::time::Instant::now();
        }
        if job.as_ref().is_some_and(|j| j.is_finished()) {
            match job.take().unwrap().await {
                Ok(Ok(update)) => prepared = Some(update),
                Ok(Err(e)) => tracing::debug!(error=%e,"No applicable publisher update"),
                Err(e) => tracing::warn!(error=%e,"Update worker ended"),
            }
        }
        if let Some(status) = child.try_wait()? {
            if status.code() == Some(76) {
                return Ok(false);
            }
            if shutdown_at.is_some() && prepared.is_some() {
                if rl_platform::observe_game().running {
                    return Ok(true);
                }
                let Some(_owner) = crate::switch::reserve(&profile).await? else {
                    continue;
                };
                let (release, path) = prepared.take().unwrap();
                let result = tokio::task::spawn_blocking(move || {
                    rl_platform::broker_request(rl_platform::BrokerRequest::ApplyUpdate {
                        staging: path.to_string_lossy().into(),
                        release,
                    })
                })
                .await?;
                if result.is_ok() {
                    return Ok(true);
                }
                tracing::warn!("Update activation deferred; restarting installed release");
                return Ok(true);
            }
            if !healthy && state.pending_health && !rl_platform::observe_game().running {
                let Some(owner) = crate::switch::reserve(&profile).await? else {
                    continue;
                };
                crate::switch::rollback(root, &state.active, &owner)?;
                return Ok(true);
            }
            ensure!(status.success(), "Desktop exited unexpectedly");
            return Ok(false);
        }
        if prepared.is_some()
            && shutdown_at.is_none_or(|t: std::time::Instant| {
                t.elapsed() >= std::time::Duration::from_secs(10)
            })
            && !rl_platform::observe_game().running
            && !data.join("session.active").exists()
        {
            request_idle_exit(&mut child)?;
            shutdown_at = Some(std::time::Instant::now());
        }
        if !healthy
            && start.elapsed() > std::time::Duration::from_secs(45)
            && state.pending_health
            && !rl_platform::observe_game().running
        {
            let since = if let Some(since) = recovery_requested {
                since
            } else {
                request_idle_exit(&mut child)?;
                let now = std::time::Instant::now();
                recovery_requested = Some(now);
                now
            };
            if since.elapsed() < std::time::Duration::from_secs(10) {
                continue;
            }
            let Some(owner) = crate::switch::reserve(&profile).await? else {
                continue;
            };
            child.kill()?;
            let _ = child.wait();
            crate::switch::rollback(root, &state.active, &owner)?;
            return Ok(true);
        }
    }
}

fn request_idle_exit(child: &mut std::process::Child) -> Result<()> {
    if let Some(pipe) = child.stdin.as_mut()
        && let Err(error) = pipe.write_all(b"shutdown\n")
        && error.kind() != std::io::ErrorKind::BrokenPipe
    {
        return Err(error.into());
    }
    Ok(())
}
