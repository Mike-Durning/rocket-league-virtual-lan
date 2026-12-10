use super::*;
use crate::picking::ReviewTarget;
impl eframe::App for Companion {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive(ctx);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.targets.begin(ctx.viewport_rect());
        #[cfg(windows)]
        self.update_geometry(&ctx);
        #[cfg(windows)]
        for dropped in ctx.input(|i| i.raw.dropped_files.clone()) {
            let path = dropped.path();
            self.send(AppCommand::StageImport {
                path: path.to_string_lossy().into(),
                main_file: None,
            });
        }
        egui::Panel::top("header").show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.heading(RichText::new("RL LAN").color(Color32::from_rgb(113, 203, 245)))
                    .review(&self.targets, "app.title", "RL LAN", "heading");
                ui.label("COMPANION");
                ui.separator();
                ui.label("Custom maps. Your community.");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = if self.view.network_ready {
                        "Virtual LAN connected"
                    } else {
                        "Virtual LAN inactive"
                    };
                    ui.label(RichText::new(text).color(if self.view.network_ready {
                        Color32::LIGHT_GREEN
                    } else {
                        Color32::GRAY
                    }))
                    .review(&self.targets, "network.status", text, "status");
                });
            });
            ui.add_space(8.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.view.status);
                if let Some(progress) = self.view.transfer_progress {
                    let cancel = if self.view.room.is_some() {
                        "Cancel sync and leave"
                    } else {
                        "Cancel transfer"
                    };
                    if ui
                        .button(cancel)
                        .review(&self.targets, "transfer.cancel", cancel, "button")
                        .clicked()
                    {
                        self.send(AppCommand::CancelTransfer);
                    }
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .show_percentage()
                            .desired_width(180.0),
                    )
                    .review(
                        &self.targets,
                        "transfer.progress",
                        "Transfer progress",
                        "progressbar",
                    );
                }
            });
            if let Some(error) = self.view.error.as_ref().or(self.ui_error.as_ref()) {
                ui.colored_label(Color32::from_rgb(255, 160, 140), error);
            }
        });
        egui::Panel::left("navigation")
            .exact_size(170.0)
            .show(ui, |ui| {
                ui.add_space(18.0);
                for key in self.local.navigation.clone() {
                    let Some((page, label)) = crate::appearance::page(&key) else {
                        continue;
                    };
                    let button = ui.selectable_label(self.page == page, label);
                    self.targets
                        .widget(ui, &button, format!("nav.{key}"), label, "tab");
                    if button.clicked() {
                        self.page = page;
                    }
                }
                ui.separator();
                let host = if cfg!(target_arch = "wasm32") {
                    "Browser"
                } else {
                    "Windows x64"
                };
                ui.small(format!("v{} · {host}", env!("CARGO_PKG_VERSION")));
                ui.label("Steam + Epic");
                if self.engine.is_stopped()
                    && ui
                        .button("Start engine")
                        .review(&self.targets, "engine.start", "Start engine", "button")
                        .clicked()
                {
                    self.send(AppCommand::Start);
                }
                #[cfg(windows)]
                if ui.button("Quit companion").clicked() {
                    crate::window::request_shell_exit();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(14.0);
            match self.page {
                Page::Play => {
                    egui::ScrollArea::vertical()
                        .id_salt("play-content")
                        .show(ui, |ui| self.play(ui));
                }
                Page::Maps => self.maps(ui),
                Page::Rooms => self.rooms(ui),
                Page::Friends => {
                    egui::ScrollArea::vertical()
                        .id_salt("friends-content")
                        .show(ui, |ui| self.friends(ui));
                }
                Page::Settings => {
                    egui::ScrollArea::vertical()
                        .id_salt("settings-content")
                        .show(ui, |ui| self.settings_page(ui));
                }
            }
        });
        self.targets.finish();
        #[cfg(target_arch = "wasm32")]
        if self
            .local
            .saved_view
            .as_ref()
            .is_none_or(|(page, theme, order)| {
                *page != self.page || *theme != self.local.theme || *order != self.local.navigation
            })
        {
            self.local.page = self.page;
            if let Some(storage) = _frame.storage_mut() {
                self.local.save(storage);
            }
            self.local.saved_view =
                Some((self.page, self.local.theme, self.local.navigation.clone()));
        }
        #[cfg(windows)]
        if self.view.revision > 0 {
            crate::window::signal_first_view();
        }
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.local.page = self.page;
        self.local.save(storage);
        #[cfg(windows)]
        if let Some((placement, _)) = self.local.last_geometry.take()
            && !self.view.settings.frontend_revision.is_empty()
            && self.view.settings.frontend.window.as_ref() != Some(&placement)
        {
            self.send(AppCommand::SetPlacement {
                revision: self.view.settings.frontend_revision.clone(),
                window: Some(placement),
            });
        }
    }
}
