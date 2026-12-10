use crate::app::Companion;
use crate::picking::ReviewTarget;
use eframe::egui::{self, Color32, RichText};
use rl_protocol::*;
impl Companion {
    pub fn play(&mut self, ui: &mut egui::Ui) {
        self.targets
            .heading(ui, "play.title", "Play custom maps together");
        ui.label("Host a room or accept an invitation. Map files and connection details stay in the companion.");
        ui.add_space(12.0);
        if let Some(room) = self.view.room.clone() {
            ui.horizontal(|ui| {
                self.targets
                    .heading(ui, format!("room.{}.title", room.id), &room.name);
                if ui
                    .button("Leave room")
                    .review(&self.targets, "play.leave", "Leave room", "button")
                    .clicked()
                {
                    self.send(AppCommand::Leave);
                }
            });
            ui.label(format!(
                "Map: {}",
                room.map
                    .as_ref()
                    .map(|m| m.name.as_str())
                    .unwrap_or("Waiting for host")
            ));
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    for (id, label, ready) in [
                        ("peer", "Peer session", true),
                        ("network", "Virtual LAN", self.view.network_ready),
                        ("files", "Game files", self.view.map_ready),
                        ("match", "Match observed", self.view.match_observed),
                    ] {
                        status(ui, label, ready).review(
                            &self.targets,
                            format!("play.status.{id}"),
                            label,
                            "status",
                        );
                    }
                });
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.view.network_ready,
                        egui::Button::new("1. Prepare LAN + map"),
                    )
                    .review(
                        &self.targets,
                        "play.prepare",
                        "1. Prepare LAN + map",
                        "button",
                    )
                    .clicked()
                {
                    self.send(AppCommand::Prepare);
                }
                if ui
                    .add_enabled(
                        self.view.map_ready && self.view.network_ready,
                        egui::Button::new("2. Launch Rocket League"),
                    )
                    .review(
                        &self.targets,
                        "play.launch",
                        "2. Launch Rocket League",
                        "button",
                    )
                    .clicked()
                {
                    self.send(AppCommand::Launch);
                }
                if ui
                    .add_enabled(
                        self.view.map_ready && self.view.network_ready,
                        egui::Button::new("Mark ready"),
                    )
                    .review(&self.targets, "play.ready", "Mark ready", "button")
                    .clicked()
                {
                    self.send(AppCommand::Ready { ready: true });
                }
            });
            if let Some(invite) = &self.view.invite {
                ui.horizontal(|ui| {
                    if ui
                        .button("Copy invitation")
                        .review(
                            &self.targets,
                            "play.copy-invite",
                            "Copy invitation",
                            "button",
                        )
                        .clicked()
                    {
                        ui.ctx().copy_text(invite.clone());
                    }
                    ui.small("Contains a private room access token. Share with intended players.");
                });
            }
            ui.separator();
            self.room_members(ui, &room);
            ui.separator();
            self.targets
                .heading(ui, "play.finish", "Finish in Rocket League");
            if room.host == self.view.identity {
                ui.label("3. Play → Private Match → Create LAN Match.");
                ui.label("4. Arena: Utopia Retro. Choose the room's game mode and mutators; clear the match password, then create.");
            } else {
                ui.label("3. Play → Private Match → Join LAN Match.");
                ui.label("4. Select the host's LAN lobby after the host creates it.");
            }
            ui.label(format!(
                "Mode: {} · Team size: {} · {}",
                room.settings.mode, room.settings.team_size, room.settings.mutators
            ));
            ui.add_space(8.0);
            ui.small("Close Rocket League before changing/restoring map files. A host disconnect ends the room.");
            let n = &self.view.network;
            ui.separator();
            ui.label(format!(
                "{} · {:.1} ms RTT · {:.2}% QUIC loss · {} received / {} sent frames · {} local drops",
                if n.direct {
                    "Direct path"
                } else {
                    "Relay or path not yet measured"
                },
                n.latency_ms,
                n.packet_loss_percent,
                n.received_frames,
                n.sent_frames,
                n.dropped_frames
            ));
            return;
        }
        ui.horizontal(|ui| {
            let label = ui.label("Your display name");
            ui.text_edit_singleline(&mut self.player)
                .review(&self.targets, "play.player", "Your display name", "textbox")
                .labelled_by(label.id);
        });
        if ui.available_width() < 680.0 {
            ui.group(|ui| self.host_form(ui));
            ui.add_space(4.0);
            ui.group(|ui| self.join_form(ui));
        } else {
            ui.columns(2, |columns| {
                columns[0].group(|ui| self.host_form(ui));
                columns[1].group(|ui| self.join_form(ui));
            });
        }
        if !self.view.broker_available {
            ui.add_space(16.0);
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "First-time setup is required before the app can prepare a playable virtual LAN.",
            );
            if ui
                .button("Open setup instructions")
                .review(
                    &self.targets,
                    "play.setup",
                    "Open setup instructions",
                    "button",
                )
                .clicked()
            {
                self.page = crate::app::Page::Settings;
            }
        }
    }
}
pub(super) fn status(ui: &mut egui::Ui, label: &str, ready: bool) -> egui::Response {
    ui.label(
        RichText::new(format!("{} {label}", if ready { "●" } else { "○" })).color(if ready {
            Color32::LIGHT_GREEN
        } else {
            Color32::GRAY
        }),
    )
}
