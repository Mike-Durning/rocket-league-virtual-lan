use crate::{app::Companion, picking::ReviewTarget};
use eframe::egui;
use rl_protocol::AppCommand;

impl Companion {
    pub(super) fn import_form(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            #[cfg(target_arch = "wasm32")]
            ui.label("Enter the path to a .udk, .upk, ZIP or map folder on the engine's PC.");
            #[cfg(not(target_arch = "wasm32"))]
            ui.label(
                "Import a .udk, .upk, ZIP or map folder. You can also drag files onto the window.",
            );
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("Import path");
                ui.text_edit_singleline(&mut self.import_path)
                    .review(&self.targets, "maps.import.path", "Import path", "textbox")
                    .labelled_by(label.id);
                if ui
                    .button("Preview import")
                    .review(
                        &self.targets,
                        "maps.import.preview",
                        "Preview import",
                        "button",
                    )
                    .clicked()
                {
                    self.send(AppCommand::StageImport {
                        path: self.import_path.clone(),
                        main_file: (!self.main_file.trim().is_empty())
                            .then(|| self.main_file.clone()),
                    });
                }
            });
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("Main map filename (only for ambiguous packages)");
                ui.text_edit_singleline(&mut self.main_file)
                    .review(
                        &self.targets,
                        "maps.import.main",
                        "Main map filename",
                        "textbox",
                    )
                    .labelled_by(label.id);
            });
        });
    }
}
