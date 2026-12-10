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
            let envelope = crate::manual::read_envelope(source)?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs();
            let manifest = verify_release(&envelope, &publisher.public_key, now, 0)?;
            Some((envelope, manifest))
        } else {
            ensure!(
                cfg!(debug_assertions),
                "Unsigned optimized builds cannot install; configure publisher signing for distribution"
            );
            None
        };
        if let Some((_, manifest)) = &signed {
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
        let active_path = root.join("active.json");
        let original = if active_path.try_exists()? {
            let state = crate::launcher::activation(&root)?;
            ensure!(
                !state.pending_health && state.active == version,
                "Repair requires the active version. Use Apply installed update for a newer MSI."
            );
            if state.highest_sequence > 0 {
                let Some((envelope, manifest)) = &signed else {
                    anyhow::bail!("Repair requires a signed payload");
                };
                let active = root.join("versions").join(version);
                if active.join("release.json").try_exists()? {
                    let expected = crate::manual::read_envelope(&active)?;
                    ensure!(
                        expected.payload == envelope.payload
                            && expected.signature == envelope.signature,
                        "Repair requires the original signed payload for the active version"
                    );
                } else {
                    ensure!(
                        manifest.sequence == state.highest_sequence,
                        "Repair sequence mismatch"
                    );
                }
            }
            Some(state)
        } else {
            None
        };
        let payload = crate::installation_payload::prepare(source, &root, signed.as_ref())?;
        let _restart = crate::repair_service::Restart::stop(&root)?;
        let current = active_path
            .try_exists()?
            .then(|| crate::launcher::activation(&root))
            .transpose()?;
        ensure!(
            current == original,
            "The active release changed. Reopen Network Setup."
        );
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
        let mut activation = current.clone().unwrap_or_else(|| ActivationState {
            active: version.into(),
            ..Default::default()
        });
        if let Some((_, manifest)) = &signed {
            activation.highest_sequence = activation.highest_sequence.max(manifest.sequence);
        }
        if current.as_ref() != Some(&activation) {
            rl_maps::atomic_json(&active_path, &activation)?;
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
