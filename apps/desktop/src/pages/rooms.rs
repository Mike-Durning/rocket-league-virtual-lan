use crate::app::Companion;
use crate::picking::ReviewTarget;
use eframe::egui;
use rl_protocol::*;
impl Companion {
    pub fn rooms(&mut self, ui: &mut egui::Ui) {
        self.targets.heading(ui, "rooms.title", "Community rooms");
        ui.label(
            "Browse the community you choose. There is no centrally operated global directory.",
        );
        ui.horizontal(|ui| {
            let label = ui.label("Community HTTPS URL");
            ui.text_edit_singleline(&mut self.server_input)
                .review(&self.targets, "rooms.server", "Community URL", "textbox")
                .labelled_by(label.id);
            if ui
                .button("Connect")
                .review(&self.targets, "rooms.connect", "Connect", "button")
                .clicked()
            {
                self.send(AppCommand::SetServer {
                    url: self.server_input.clone(),
                });
            }
            if ui
                .button("Refresh rooms")
                .review(&self.targets, "rooms.refresh", "Refresh rooms", "button")
                .clicked()
            {
                self.send(AppCommand::RefreshRooms);
            }
        });
        ui.horizontal(|ui| {
            let label = ui.label("Player name");
            ui.text_edit_singleline(&mut self.player)
                .review(&self.targets, "rooms.player", "Player name", "textbox")
                .labelled_by(label.id);
        });
        ui.separator();
        if self.view.public_rooms.is_empty() {
            ui.label(
                "No active public rooms. Connect to a server, refresh, or publish your own room.",
            );
        }
        let rooms = self.view.public_rooms.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for room in rooms {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.strong(&room.name).review(
                                &self.targets,
                                format!("room.{}.title", room.id),
                                room.name.as_str(),
                                "heading",
                            );
                            ui.label(format!("{} · {}/8 players", room.map_name, room.players));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    self.view.room.is_none() && room.players < 8,
                                    egui::Button::new("Join room"),
                                )
                                .review(
                                    &self.targets,
                                    format!("room.{}.join", room.id),
                                    format!("Join {}", room.name),
                                    "button",
                                )
                                .clicked()
                            {
                                match room.invite.encode() {
                                    Ok(invite) => self.send(AppCommand::Join {
                                        invite,
                                        player: self.player.clone(),
                                    }),
                                    Err(e) => self.ui_error = Some(e.to_string()),
                                }
                            }
                        });
                    });
                })
                .response
                .review(
                    &self.targets,
                    format!("room.{}.row", room.id),
                    room.name.as_str(),
                    "group",
                );
            }
        });
    }
}
