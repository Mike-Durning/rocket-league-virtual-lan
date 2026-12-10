use crate::app::Companion;
use crate::picking::ReviewTarget;
use eframe::egui;
use rl_protocol::*;
impl Companion {
    pub fn settings_page(&mut self, ui: &mut egui::Ui) {
        self.targets
            .heading(ui, "settings.title", "Settings & repair");
        ui.label("Normal play runs without administrator rights. Setup installs the signed virtual adapter and the small broker service.");
        ui.horizontal(|ui| {
            if ui
                .button("Detect installations")
                .review(
                    &self.targets,
                    "settings.detect",
                    "Detect installations",
                    "button",
                )
                .clicked()
            {
                self.send(AppCommand::Discover);
            }
            if ui
                .add_enabled(
                    self.view.room.is_none(),
                    egui::Button::new("Check connectivity"),
                )
                .review(
                    &self.targets,
                    "settings.connectivity",
                    "Check connectivity",
                    "button",
                )
                .clicked()
            {
                self.send(AppCommand::DiagnoseNetwork);
            }
            ui.label(format!(
                "Broker: {} · TAP: {}",
                if self.view.broker_available {
                    "available"
                } else {
                    "setup required"
                },
                if self.view.driver_available {
                    "available"
                } else {
                    "setup required"
                }
            ));
        });
        for install in self.view.installs.clone() {
            ui.horizontal(|ui| {
                ui.label(format!("{} · build {}", install.launcher, install.build));
                let install_id = egui::Id::unique(&install.root).value();
                if ui
                    .button(&install.root)
                    .review(
                        &self.targets,
                        format!("install.{install_id}.select"),
                        "Select installation",
                        "button",
                    )
                    .clicked()
                {
                    self.game_path = install.root.clone();
                    self.send(AppCommand::SelectInstall { path: install.root });
                }
            });
        }
        ui.horizontal(|ui| {
            let label = ui.label("Game folder");
            ui.text_edit_singleline(&mut self.game_path)
                .review(
                    &self.targets,
                    "settings.game.path",
                    "Game folder",
                    "textbox",
                )
                .labelled_by(label.id);
            egui::ComboBox::from_id_salt("manual-launcher")
                .selected_text(if self.manual_launcher == "steam" {
                    "Steam"
                } else {
                    "Epic"
                })
                .show_ui(ui, |ui| {
                    for (value, name) in [("steam", "Steam"), ("epic:Sugar", "Epic")] {
                        ui.selectable_value(&mut self.manual_launcher, value.into(), name)
                            .review(
                                &self.targets,
                                format!("settings.launcher.{name}"),
                                name,
                                "option",
                            );
                    }
                })
                .response
                .review(
                    &self.targets,
                    "settings.launcher",
                    "Game launcher",
                    "combobox",
                );
            if ui
                .button("Use this game folder")
                .review(
                    &self.targets,
                    "settings.game.use",
                    "Use this game folder",
                    "button",
                )
                .clicked()
            {
                self.send(AppCommand::SelectManualInstall {
                    root: self.game_path.clone(),
                    launcher: self.manual_launcher.clone(),
                });
            }
        });
        ui.separator();
        self.targets
            .heading(ui, "settings.installation", "Installation");
        ui.label("Release installers bundle all app components and the approved signed TAP package. Source builds require the signed driver INF directory as setup input.");
        #[cfg(windows)]
        if ui.button("Open setup / repair").clicked() {
            std::thread::spawn(|| {
                if let Ok(exe) = std::env::current_exe() {
                    let setup = exe.parent().unwrap().join("rl-setup.exe");
                    let mut cmd = std::process::Command::new(setup);
                    let args: Vec<_> = std::env::args_os().collect();
                    if let Some(pair) = args.windows(2).find(|p| p[0] == "--profile") {
                        cmd.arg("--profile").arg(&pair[1]);
                    }
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000);
                    let _ = cmd.spawn();
                }
            });
        }
        if ui
            .add_enabled(
                self.view.room.is_none(),
                egui::Button::new("Restore original game files"),
            )
            .review(
                &self.targets,
                "settings.restore",
                "Restore original game files",
                "button",
            )
            .clicked()
        {
            self.send(AppCommand::Restore);
        }
        ui.separator();
        self.targets.heading(ui, "settings.updates", "Updates");
        ui.label("Publisher-signed fixes download automatically and apply when your session and game are closed. Failed startup health checks can roll back to the previous version.");
        match rl_protocol::configured_publisher() {
            Ok(Some(p)) => {
                ui.label(format!("Publisher feed: {}", p.feed_url));
            }
            _ => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Development build: publisher signing key and update feed are not configured.",
                );
            }
        }
        ui.separator();
        self.targets
            .heading(ui, "settings.match", "Match observation");
        ui.label("Optional: before launching, set PacketSendRate=1 and WebPort=49124 under [TAGame.MatchStatsExporter_TA] in TAGame/Config/TAStatsAPI.ini (or DefaultStatsAPI.ini). The companion only reads the local Stats API. Restart the game after changing this setting.");
        ui.separator();
        self.targets
            .heading(ui, "settings.diagnostics.title", "Diagnostics");
        ui.label(
            "The export excludes invitation secrets, identity keys, and user directory paths.",
        );
        if ui
            .button("Export diagnostics to profile folder")
            .review(
                &self.targets,
                "settings.diagnostics",
                "Export diagnostics to profile folder",
                "button",
            )
            .clicked()
        {
            self.send(AppCommand::ExportDiagnostics {
                path: String::new(),
            });
        }
        self.engine_options(ui);
        self.appearance_panel(ui);
        self.operation_panel(ui);
    }
}
