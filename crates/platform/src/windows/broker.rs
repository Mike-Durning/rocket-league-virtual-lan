use super::native::*;
use crate::*;
use anyhow::{Result, ensure};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
struct Lease {
    pid: u32,
    octet: u8,
    slot: u8,
    process: OwnedHandle,
    adapter: OwnedHandle,
}
struct Broker {
    config: BrokerConfig,
    lease: Option<Lease>,
}
struct GameRecovery;
impl GameRecovery {
    fn restore() -> Result<()> {
        let tx = rl_maps::GameTransaction::new(machine_root().join("recovery"))?;
        let report = tx.restore()?;
        ensure!(
            report.conflicts.is_empty(),
            "External game changes preserved; manual review required: {:?}",
            report.conflicts
        );
        Ok(())
    }
}
impl Broker {
    fn apply(&mut self, request: BrokerRequest, pid: u32) -> Result<BrokerResponse> {
        let mut response = BrokerResponse {
            ok: true,
            driver_available: super::driver::all_tap_adapters()?
                .contains(&self.config.adapter_guid),
            ..Default::default()
        };
        if !matches!(
            request,
            BrokerRequest::Status
                | BrokerRequest::ApplyUpdate { .. }
                | BrokerRequest::ConfirmHealthy { .. }
                | BrokerRequest::Rollback
        ) {
            ensure!(
                self.lease.as_ref().is_none_or(|l| l.pid == pid),
                "Another engine owns the active session"
            );
        }
        match request {
            BrokerRequest::Status => {
                response.message = "Broker ready".into();
            }
            BrokerRequest::PrepareMap { game_root, map_id } => {
                ensure!(
                    !super::process::game_running(),
                    "Close Rocket League before preparing map files"
                );
                let game = crate::validate_install(Path::new(&game_root), "steam")?;
                rl_maps::reject_reparse(Path::new(&game.root))?;
                let cache =
                    rl_maps::MapCache::new(Path::new(&self.config.user_data_root).join("cache"))?;
                let map = cache.load(&map_id)?;
                rl_maps::GameTransaction::new(machine_root().join("recovery"))?.prepare(
                    &cache,
                    &map,
                    Path::new(&game.root),
                )?;
                response.message = "Map prepared; Utopia Retro now loads the custom map".into();
            }
            BrokerRequest::Restore => {
                ensure!(
                    !super::process::game_running(),
                    "Close Rocket League before restoring game files"
                );
                GameRecovery::restore()?;
                response.message = "Game files restored".into();
            }
            BrokerRequest::OpenAdapter {
                room_id,
                slot,
                game_root,
            } => self.open_adapter(pid, room_id, slot, game_root, &mut response)?,
            BrokerRequest::ApplyUpdate { staging, release } => {
                ensure!(
                    self.lease.is_none()
                        && !super::process::game_running()
                        && !rl_maps::GameTransaction::new(machine_root().join("recovery"))?
                            .pending(),
                    "Update deferred until the session and game-file transaction finish"
                );
                response.message = super::update_install::apply(&self.config, &staging, &release)?;
            }
            BrokerRequest::ConfirmHealthy { version } => {
                super::update_install::healthy(Path::new(&self.config.install_root), &version)?;
                response.message = "Release health confirmed".into();
            }
            BrokerRequest::Rollback => {
                ensure!(
                    self.lease.is_none() && !super::process::game_running(),
                    "Close the game before rolling back"
                );
                super::update_install::rollback(Path::new(&self.config.install_root))?;
            }
            BrokerRequest::CloseAdapter => {
                self.cleanup()?;
                response.message = "Virtual LAN disconnected".into();
            }
        }
        Ok(response)
    }
    fn cleanup(&mut self) -> Result<()> {
        if let Some(l) = self.lease.take() {
            let _ = set_media(l.adapter.as_raw_handle(), false);
            let _ = super::ip::clear(&self.config.adapter_guid, l.octet, l.slot);
        }
        super::firewall::clear()?;
        network_recovery::forget()?;
        if !super::process::game_running() {
            GameRecovery::restore()?;
        }
        Ok(())
    }
}

mod adapter_control;
mod adapter_lease;
mod listener;
mod local_authentication;
mod network_recovery;
use adapter_control::{set_media, virtual_octet};
pub use listener::serve;
use local_authentication::{authenticate, process_request, respond};
