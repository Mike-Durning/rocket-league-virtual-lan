use anyhow::{Result, ensure};
use rl_protocol::*;
use std::path::Path;
pub fn install(
    source: &Path,
    driver_inf: Option<&Path>,
    owner_sid: &str,
    user_data: &Path,
) -> Result<()> {
    #[cfg(not(windows))]
    {
        let _ = (source, driver_inf, owner_sid, user_data);
        anyhow::bail!("Desktop installation is Windows-only");
    }
    #[cfg(windows)]
    {
        let root = rl_platform::installed_root();
        ensure!(source.is_dir(), "Installation payload folder is missing");
        let signed = if let Some(publisher) = configured_publisher()? {
            let envelope: SignedRelease =
                serde_json::from_reader(std::fs::File::open(source.join("release.json"))?)?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs();
            Some(verify_release(&envelope, &publisher.public_key, now, 0)?)
        } else {
            ensure!(
                cfg!(debug_assertions),
                "Unsigned optimized builds cannot install; configure publisher signing for distribution"
            );
            None
        };
        if let Some(manifest) = &signed {
            ensure!(
                manifest.version == env!("CARGO_PKG_VERSION"),
                "Installer version differs from signed payload"
            );
        }
        ensure!(
            !rl_platform::observe_game().running
                && (!user_data.join("session.active").exists() || !rl_platform::engine_running()),
            "Close the game and leave the room before installation/repair"
        );
        std::fs::create_dir_all(root.join("versions"))?;
        rl_platform::protect_directory(&root)?;
        let version = env!("CARGO_PKG_VERSION");
        let payload = crate::installation_payload::prepare(source, &root, signed.as_ref())?;
        let _restart = crate::repair_service::Restart::stop(&root)?;
        let target = payload.activate()?;
        for name in ["rl-launcher.exe", "rl-broker.exe", "rl-setup.exe"] {
            let destination = root.join(name);
            if !destination.exists()
                || rl_maps::hash_file(&destination)? != rl_maps::hash_file(&target.join(name))?
            {
                let replacement = root.join(format!(".replace-{}", uuid::Uuid::new_v4()));
                rl_maps::synced_copy(&target.join(name), &replacement)?;
                std::fs::rename(replacement,&destination).map_err(|e|anyhow::anyhow!("Close the companion and run setup from the payload folder to repair {name}: {e}"))?;
            }
        }
        let machine = rl_platform::machine_root();
        std::fs::create_dir_all(&machine)?;
        rl_platform::protect_directory(&machine)?;
        let adapter = if let Some(guid) = rl_platform::find_adapter()? {
            guid
        } else {
            rl_platform::install_driver(driver_inf.ok_or_else(|| {
                anyhow::anyhow!("Select the signed TAP driver INF package on first installation")
            })?)?
        };
        let config = rl_platform::BrokerConfig {
            version: 1,
            owner_sid: owner_sid.into(),
            user_data_root: user_data.to_string_lossy().into(),
            install_root: root.to_string_lossy().into(),
            adapter_guid: adapter,
        };
        rl_maps::atomic_json(&machine.join("broker.json"), &config)?;
        if !root.join("active.json").exists() {
            rl_maps::atomic_json(
                &root.join("active.json"),
                &ActivationState {
                    active: version.into(),
                    previous: None,
                    highest_sequence: signed.as_ref().map(|m| m.sequence).unwrap_or(0),
                    pending_health: false,
                },
            )?;
        }
        rl_platform::install_service(&root.join("rl-broker.exe"))?;
        // Windows Installer owns current-user shortcuts, URI and product registration.
        Ok(())
    }
}
pub fn uninstall() -> Result<()> {
    #[cfg(windows)]
    {
        ensure!(
            !rl_platform::observe_game().running,
            "Close Rocket League before uninstalling"
        );
        let tx = rl_maps::GameTransaction::new(rl_platform::machine_root().join("recovery"))?;
        let report = tx.restore()?;
        ensure!(
            report.conflicts.is_empty(),
            "External game changes preserved; review recovery before uninstalling"
        );
        rl_platform::uninstall_service()?;
        rl_platform::remove_companion_adapter()?;
        rl_platform::unregister_application()?;
        crate::uninstall_files::remove_installation()?;
    }
    Ok(())
}
