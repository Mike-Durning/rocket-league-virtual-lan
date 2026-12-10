use crate::app::Companion;
use crate::picking::ReviewTarget;
use eframe::egui;
use rl_protocol::*;
impl Companion {
    pub fn friends(&mut self, ui: &mut egui::Ui) {
        self.targets
            .heading(ui, "friends.title", "Friends & Discord");
        ui.label("App friends belong to the selected community. Discord linking is optional.");
        ui.horizontal(|ui| {
            if ui
                .button("Copy my app identity")
                .review(
                    &self.targets,
                    "friends.copy",
                    "Copy my app identity",
                    "button",
                )
                .clicked()
            {
                ui.ctx().copy_text(self.view.identity.clone());
            }
            if ui
                .button("Refresh friends")
                .review(
                    &self.targets,
                    "friends.refresh",
                    "Refresh friends",
                    "button",
                )
                .clicked()
            {
                self.send(AppCommand::RefreshRooms);
            }
            if ui
                .button("Link Discord account")
                .review(
                    &self.targets,
                    "friends.discord",
                    "Link Discord account",
                    "button",
                )
                .clicked()
            {
                self.send(AppCommand::DiscordLogin);
            }
        });
        let mut presence = self.view.discord_enabled;
        if ui
            .checkbox(&mut presence, "Show custom-map room presence in Discord")
            .review(
                &self.targets,
                "friends.presence",
                "Show room presence in Discord",
                "checkbox",
            )
            .changed()
        {
            self.send(AppCommand::DiscordPresence { enabled: presence });
        }
        ui.small("This integrates login and presence, not access to your Discord friends list.");
        ui.separator();
        let label = ui.label("Friend's app identity");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.friend_input)
                .review(
                    &self.targets,
                    "friends.identity",
                    "Friend identity",
                    "textbox",
                )
                .labelled_by(label.id);
            if ui
                .button("Send friend request")
                .review(
                    &self.targets,
                    "friends.request",
                    "Send friend request",
                    "button",
                )
                .clicked()
            {
                self.send(AppCommand::Friend {
                    identity: self.friend_input.clone(),
                    action: "request".into(),
                });
            }
        });
        for friend in self.view.friends.clone() {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}… · {}",
                    friend.identity.chars().take(16).collect::<String>(),
                    friend.status
                ))
                .review(
                    &self.targets,
                    format!("friend.{}.status", friend.identity),
                    "Friend status",
                    "rowheader",
                );
                if friend.status == "incoming"
                    && ui
                        .button("Accept")
                        .review(
                            &self.targets,
                            format!("friend.{}.accept", friend.identity),
                            "Accept request",
                            "button",
                        )
                        .clicked()
                {
                    self.send(AppCommand::Friend {
                        identity: friend.identity.clone(),
                        action: "accept".into(),
                    });
                }
                if ui
                    .button("Remove")
                    .review(
                        &self.targets,
                        format!("friend.{}.remove", friend.identity),
                        "Remove friend",
                        "button",
                    )
                    .clicked()
                {
                    self.send(AppCommand::Friend {
                        identity: friend.identity.clone(),
                        action: "remove".into(),
                    });
                }
                if ui
                    .button("Block")
                    .review(
                        &self.targets,
                        format!("friend.{}.block", friend.identity),
                        "Block friend",
                        "button",
                    )
                    .clicked()
                {
                    self.send(AppCommand::Friend {
                        identity: friend.identity.clone(),
                        action: "block".into(),
                    });
                }
            })
            .response
            .review(
                &self.targets,
                format!("friend.{}.row", friend.identity),
                "Friend",
                "row",
            );
        }
    }
}
