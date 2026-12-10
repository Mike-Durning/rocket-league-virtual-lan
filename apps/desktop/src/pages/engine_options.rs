use crate::{app::Companion, picking::ReviewTarget};
use eframe::egui;
use rl_protocol::{AppCommand, NoticeFilter};

impl Companion {
    pub(super) fn engine_options(&self, ui: &mut egui::Ui) {
        if self.view.settings.engine_revision.is_empty() {
            return;
        }
        let current = &self.view.settings.engine;
        let mut next = current.clone();
        crate::disclosure::section(ui, "Engine and tray", |ui| {
            ui.checkbox(
                &mut next.resident,
                "Keep the engine running after the window closes",
            )
            .review(
                &self.targets,
                "engine.resident",
                "Keep the engine running",
                "checkbox",
            );
            if !next.resident {
                ui.horizontal(|ui| {
                    ui.label("Idle timeout in seconds");
                    ui.add(egui::DragValue::new(&mut next.idle_seconds).range(1..=3600))
                        .review(
                            &self.targets,
                            "engine.idle",
                            "Idle timeout in seconds",
                            "spinbutton",
                        );
                });
            }
            ui.checkbox(&mut next.start_tray_only, "Start in the system tray")
                .review(
                    &self.targets,
                    "engine.tray-start",
                    "Start in the system tray",
                    "checkbox",
                );
            ui.label("Count unread job results in the tray");
            ui.horizontal_wrapped(|ui| {
                for (filter, label) in [
                    (NoticeFilter::All, "All"),
                    (NoticeFilter::Completed, "Completed"),
                    (NoticeFilter::Failed, "Failed"),
                    (NoticeFilter::Off, "Off"),
                ] {
                    ui.selectable_value(&mut next.notifications, filter, label)
                        .review(
                            &self.targets,
                            format!("notifications.{filter:?}"),
                            label,
                            "radio",
                        );
                }
            });
        })
        .header_response
        .review(&self.targets, "engine.options", "Engine and tray", "button");
        if &next != current {
            self.send(AppCommand::SetEngineOptions {
                revision: self.view.settings.engine_revision.clone(),
                options: next,
            });
        }
    }
}
