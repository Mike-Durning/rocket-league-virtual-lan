use super::play::status;
use crate::{app::Companion, picking::ReviewTarget};
use eframe::egui;
use rl_protocol::{AppCommand, RoomState};

impl Companion {
    pub(super) fn room_members(&self, ui: &mut egui::Ui, room: &RoomState) {
        ui.strong("Players")
            .review(&self.targets, "play.players", "Players", "heading");
        for member in &room.members {
            let record = format!("room.{}.member.{}", room.id, member.endpoint);
            ui.horizontal(|ui| {
                status(ui, &member.name, member.ready).review(
                    &self.targets,
                    format!("{record}.status"),
                    &member.name,
                    "status",
                );
                if room.host == self.view.identity && member.endpoint != room.host {
                    for (action, label, ban) in
                        [("kick", "Kick", false), ("ban", "Ban from room", true)]
                    {
                        if ui
                            .small_button(label)
                            .review(&self.targets, format!("{record}.{action}"), label, "button")
                            .clicked()
                        {
                            self.send(AppCommand::Kick {
                                endpoint: member.endpoint.clone(),
                                ban,
                            });
                        }
                    }
                }
            })
            .response
            .review(&self.targets, format!("{record}.row"), &member.name, "row");
        }
    }
}
