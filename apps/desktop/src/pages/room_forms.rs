use crate::{app::Companion, picking::ReviewTarget};
use eframe::egui;
use rl_protocol::AppCommand;

impl Companion {
    pub(super) fn host_form(&mut self, ui: &mut egui::Ui) {
        ui.heading("Host a room").review(
            &self.targets,
            "play.host.title",
            "Host a room",
            "heading",
        );
        let label = ui.label("Room name");
        ui.text_edit_singleline(&mut self.room_name)
            .review(&self.targets, "play.host.name", "Room name", "textbox")
            .labelled_by(label.id);
        ui.label("Installed map");
        let selected = self
            .view
            .maps
            .iter()
            .find(|m| m.id == self.selected_map)
            .map(|m| m.name.as_str())
            .unwrap_or("Import a map first");
        egui::ComboBox::from_id_salt("host-map")
            .selected_text(selected)
            .width(ui.available_width().min(300.0))
            .show_ui(ui, |ui| {
                for m in &self.view.maps {
                    ui.selectable_value(&mut self.selected_map, m.id.clone(), &m.name)
                        .review(
                            &self.targets,
                            format!("play.host.map.{}", m.id),
                            &m.name,
                            "option",
                        );
                }
            })
            .response
            .review(&self.targets, "play.host.map", "Installed map", "combobox");
        egui::ComboBox::from_id_salt("mode")
            .selected_text(&self.settings.mode)
            .show_ui(ui, |ui| {
                for mode in ["Soccar", "Hoops", "Dropshot", "Snow Day", "Rumble"] {
                    ui.selectable_value(&mut self.settings.mode, mode.into(), mode)
                        .review(
                            &self.targets,
                            format!("play.host.mode.{mode}"),
                            mode,
                            "option",
                        );
                }
            })
            .response
            .review(&self.targets, "play.host.mode", "Game mode", "combobox");
        ui.add(egui::Slider::new(&mut self.settings.team_size, 1..=4).text("players per team"))
            .review(
                &self.targets,
                "play.host.team-size",
                "Players per team",
                "slider",
            );
        let label = ui.label("Mutators / notes");
        ui.text_edit_singleline(&mut self.settings.mutators)
            .review(
                &self.targets,
                "play.host.mutators",
                "Mutators and notes",
                "textbox",
            )
            .labelled_by(label.id);
        ui.checkbox(&mut self.public_room, "Publish on selected community")
            .review(
                &self.targets,
                "play.host.public",
                "Publish on selected community",
                "checkbox",
            );
        if ui
            .add_enabled(
                !self.selected_map.is_empty(),
                egui::Button::new(egui::RichText::new("Create room").strong()),
            )
            .review(&self.targets, "play.host.create", "Create room", "button")
            .clicked()
        {
            self.send(AppCommand::Host {
                name: self.room_name.clone(),
                player: self.player.clone(),
                map_id: self.selected_map.clone(),
                settings: self.settings.clone(),
                public: self.public_room,
            });
        }
    }

    pub(super) fn join_form(&mut self, ui: &mut egui::Ui) {
        ui.heading("Join a room").review(
            &self.targets,
            "play.join.title",
            "Join a room",
            "heading",
        );
        let label = ui.label("Paste a companion invitation");
        ui.add(
            egui::TextEdit::multiline(&mut self.invite_input)
                .desired_rows(5)
                .desired_width(ui.available_width()),
        )
        .review(
            &self.targets,
            "play.invitation",
            "Companion invitation",
            "textbox",
        )
        .labelled_by(label.id);
        if ui
            .add_enabled(
                !self.invite_input.trim().is_empty(),
                egui::Button::new("Join and synchronize map"),
            )
            .review(
                &self.targets,
                "play.join",
                "Join and synchronize map",
                "button",
            )
            .clicked()
        {
            self.send(AppCommand::Join {
                invite: self.invite_input.clone(),
                player: self.player.clone(),
            });
        }
        ui.small("All participants need the companion. A community relay improves connectivity between different home networks.");
    }
}
