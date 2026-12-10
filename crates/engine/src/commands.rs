use crate::runtime::Engine;
use anyhow::{Result, ensure};
use rl_protocol::*;
use serde_json::{Value, json};
impl Engine {
    pub async fn command(&mut self, command: AppCommand) -> Result<Value> {
        match command {
            AppCommand::SetEngineOptions { revision, options } => {
                self.apply_options(&revision, options)?
            }
            AppCommand::SetAppearance {
                revision,
                theme,
                navigation,
            } => self.appearance(&revision, theme, navigation)?,
            AppCommand::SetPlacement { revision, window } => self.placement(&revision, window)?,
            AppCommand::Discover => self.discover().await?,
            AppCommand::DiagnoseNetwork => self.diagnose_network().await?,
            AppCommand::SelectInstall { path } => self.select_install(path, None).await?,
            AppCommand::SelectManualInstall { root, launcher } => {
                self.select_install(root, Some(launcher)).await?
            }
            AppCommand::ApplyImport { id, revision } => {
                return self.apply_import(id, revision).await;
            }
            AppCommand::EditImport {
                id,
                revision,
                main_file,
                name,
                author,
            } => {
                let cache = self.cache.clone();
                let draft = tokio::task::spawn_blocking(move || {
                    cache.edit_draft(&id, revision, main_file, name, author)
                })
                .await??;
                return Ok(
                    json!({"draft_id": draft.id,"revision":draft.revision,"issues":draft.issues}),
                );
            }
            AppCommand::DiscardDraft { id, revision } => {
                let cache = self.cache.clone();
                tokio::task::spawn_blocking(move || cache.discard_draft(&id, revision)).await??;
                return Ok(json!({"discarded":true}));
            }
            AppCommand::Host {
                name,
                player,
                map_id,
                settings,
                public,
            } => self.host(name, player, map_id, settings, public).await?,
            AppCommand::Join { invite, player } => self.join(invite, player).await?,
            AppCommand::Leave => self.leave().await?,
            AppCommand::Ready { ready } => {
                ensure!(
                    !ready || (self.snapshot.network_ready && self.snapshot.map_ready),
                    "Prepare the map and virtual LAN before marking ready"
                );
                if let Some(s) = &self.session {
                    s.commands
                        .send(rl_transport::SessionCommand::Ready(ready))
                        .await?;
                }
            }
            AppCommand::Prepare => self.prepare().await?,
            AppCommand::Restore => {
                ensure!(
                    !self.snapshot.network_ready,
                    "Leave the room before restoring files"
                );
                let r = tokio::task::spawn_blocking(|| {
                    rl_platform::broker_request(rl_platform::BrokerRequest::Restore)
                })
                .await??;
                self.snapshot.map_ready = false;
                self.snapshot.status = r.message;
            }
            AppCommand::Launch => {
                ensure!(
                    self.snapshot.map_ready && self.snapshot.network_ready,
                    "Prepare this session before launching Rocket League"
                );
                let game = self
                    .snapshot
                    .selected_install
                    .clone()
                    .ok_or_else(|| anyhow::anyhow!("Select your game installation"))?;
                #[cfg(windows)]
                tokio::task::spawn_blocking(move || rl_platform::launch_game(&game)).await??;
                self.snapshot.status =
                    "Rocket League launched. Follow the LAN steps shown in the app.".into();
            }
            AppCommand::Kick { endpoint, ban } => {
                if let Some(s) = &self.session {
                    s.commands
                        .send(rl_transport::SessionCommand::Kick { endpoint, ban })
                        .await?;
                }
            }
            AppCommand::SetServer { url } => {
                ensure!(
                    self.session.is_none(),
                    "Leave the room before changing communities"
                );
                self.select_server(url).await?;
            }
            AppCommand::RefreshRooms => self.refresh_rooms().await?,
            AppCommand::RefreshCatalog => self.refresh_catalog().await?,
            AppCommand::RemoveMap { id } => {
                ensure!(
                    self.session.is_none(),
                    "Leave the room before removing cached maps"
                );
                let cache = self.cache.clone();
                let removed = id.clone();
                tokio::task::spawn_blocking(move || cache.remove(&removed)).await??;
                self.preferences.favorites.remove(&id);
                self.preferences.recent_maps.retain(|m| m != &id);
                self.save()?;
                self.reload_maps()?;
                self.snapshot.status =
                    "Cached map removed; original import source is preserved".into();
            }
            AppCommand::Favorite {
                id,
                expected,
                favorite,
            } => {
                ensure!(
                    self.snapshot.maps.iter().any(|m| m.id == id),
                    ControlError::new(ErrorCode::NotFound, "Unknown cached map")
                );
                ensure!(
                    self.preferences.favorites.contains(&id) == expected,
                    ControlError::new(ErrorCode::Conflict, "Favorite changed since you read it")
                );
                if favorite {
                    self.preferences.favorites.insert(id);
                } else {
                    self.preferences.favorites.remove(&id);
                }
                self.save()?;
                self.reload_maps()?;
            }
            AppCommand::ExportDiagnostics { path } => {
                let report = serde_json::json!({"app_version":env!("CARGO_PKG_VERSION"),"protocol":PROTOCOL_VERSION,"network_ready":self.snapshot.network_ready,"map_ready":self.snapshot.map_ready,"match_observed":self.snapshot.match_observed,"broker_available":self.snapshot.broker_available,"driver_available":self.snapshot.driver_available,"network":self.snapshot.network,"game_launcher":self.snapshot.selected_install.as_ref().map(|i|&i.launcher),"game_build":self.snapshot.selected_install.as_ref().map(|i|&i.build),"status":self.snapshot.status});
                let path = if path.is_empty() {
                    self.root.join("diagnostics.json")
                } else {
                    path.into()
                };
                std::fs::write(path, serde_json::to_vec_pretty(&report)?)?;
                self.snapshot.status =
                    "Diagnostics exported without invites, identity keys or user paths".into();
            }
            AppCommand::Friend { identity, action } => {
                self.snapshot.friends = self
                    .signed_post("/v1/friends", &FriendAction { identity, action })
                    .await?;
            }
            AppCommand::DiscordLogin => {
                let url: String = self
                    .signed_post("/v1/discord/start", &serde_json::json!({}))
                    .await?;
                #[cfg(windows)]
                rl_platform::open_web_url(&url)?;
            }
            AppCommand::DiscordPresence { enabled } => {
                self.preferences.discord = enabled;
                self.snapshot.discord_enabled = enabled;
                self.save()?;
                self.update_presence().await?;
            }
            AppCommand::CancelTransfer => {
                if self.session.is_some() {
                    self.leave().await?;
                }
                self.snapshot.transfer_progress = None;
                self.snapshot.status = "Transfer cancelled".into();
            }
            AppCommand::Start
            | AppCommand::Status
            | AppCommand::Snapshot
            | AppCommand::GetJob { .. }
            | AppCommand::GetSettings
            | AppCommand::MarkJobRead { .. }
            | AppCommand::ListJobs { .. }
            | AppCommand::InspectDraft { .. }
            | AppCommand::StageImport { .. }
            | AppCommand::DownloadMap { .. }
            | AppCommand::StopForUpdate
            | AppCommand::Shutdown => anyhow::bail!("Operation routed to the wrong engine worker"),
        }
        Ok(json!({"status":self.snapshot.status, "revision":self.snapshot.revision + 1}))
    }
}
