//! A version switch holds the same per-profile writer lock as the engine.
use anyhow::Result;
use rl_platform::{BrokerRequest, EngineProfile};
use rl_protocol::{AppCommand, ErrorCode};
use std::{fs::File, path::Path, time::Duration};

pub(crate) fn profile(root: &Path, version: &str) -> Result<EngineProfile> {
    let data = rl_platform::data_root()?;
    #[cfg(windows)]
    let data = {
        let path = rl_platform::machine_root().join("broker.json");
        if root == rl_platform::installed_root() && path.try_exists()? {
            let config: rl_platform::BrokerConfig = serde_json::from_reader(File::open(path)?)?;
            anyhow::ensure!(
                config.owner_sid == rl_platform::current_sid()?,
                "Network Setup belongs to a different Windows user"
            );
            config.user_data_root.into()
        } else {
            data
        }
    };
    Ok(EngineProfile {
        root: data,
        binary: root.join("versions").join(version).join("rl-engine.exe"),
    })
}

pub(crate) async fn reserve(profile: &EngineProfile) -> Result<Option<File>> {
    if let Some(owner) = profile.acquire()? {
        return Ok(Some(owner));
    }
    match profile
        .call(AppCommand::StopForUpdate, uuid::Uuid::new_v4())
        .await
    {
        Ok(_) => {}
        Err(e) if e.code == ErrorCode::Stopped => {}
        Err(e) if e.code == ErrorCode::Busy => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let end = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < end {
        if let Some(owner) = profile.acquire()? {
            return Ok(Some(owner));
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    Ok(None)
}

pub(crate) fn rollback(root: &Path, expected: &str, _owner: &File) -> Result<()> {
    let state = crate::launcher::activation(root)?;
    if state.active == expected && state.pending_health {
        rl_platform::broker_request(BrokerRequest::Rollback)?;
    }
    Ok(())
}

/// The stable bootstrap can also recover if the versioned supervisor itself fails to start.
pub(crate) fn recover_from_bootstrap(root: &Path, version: &str) -> Result<bool> {
    let profile = profile(root, version)?;
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                let Some(owner) = runtime.block_on(reserve(&profile))? else {
                    return Ok(false);
                };
                rollback(root, version, &owner)?;
                Ok(true)
            })
            .join()
            .map_err(|_| anyhow::anyhow!("Version recovery worker exited"))?
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use rl_protocol::{CONTROL_VERSION, ControlError, ControlMessage, ControlReply, ControlResult};

    #[tokio::test]
    async fn busy_engine_retains_ownership_then_an_idle_switch_excludes_a_new_writer() -> Result<()>
    {
        let root = tempfile::tempdir()?;
        let profile = EngineProfile {
            root: root.path().to_owned(),
            binary: std::env::current_exe()?,
        };
        let live_owner = profile.acquire()?.unwrap();
        let endpoint = profile.endpoint()?;
        let mut server = rl_platform::engine_listener(&endpoint, true)?;
        let responder = tokio::spawn(async move {
            let replies: [ControlResult; 2] = [
                Err(ControlError::new(ErrorCode::Busy, "Import is active")),
                Ok(serde_json::json!({"draining":true})),
            ];
            for reply in replies {
                server.connect().await?;
                let call: ControlMessage = rl_protocol::read_message(&mut server).await?;
                assert!(
                    matches!(call, ControlMessage::Call(ref request) if matches!(request.command, AppCommand::StopForUpdate))
                );
                let next = rl_platform::engine_listener(&endpoint, false)?;
                let mut current = std::mem::replace(&mut server, next);
                rl_protocol::write_message(
                    &mut current,
                    &ControlReply {
                        version: CONTROL_VERSION,
                        result: reply,
                    },
                )
                .await?;
            }
            drop(live_owner);
            Ok::<_, anyhow::Error>(())
        });
        assert!(reserve(&profile).await?.is_none());
        let reserved = reserve(&profile).await?.unwrap();
        responder.await??;
        assert!(profile.acquire()?.is_none());
        drop(reserved);
        assert!(profile.acquire()?.is_some());
        Ok(())
    }
}
