use super::*;
impl Companion {
    pub(crate) fn draft_panel(&mut self, ui: &mut egui::Ui) {
        let Some(draft) = &self.activity.draft else {
            return;
        };
        let (id, revision, applied) = (draft.id.clone(), draft.revision, draft.applied);
        let stale = self.activity.draft_conflict;
        let mut command = None;
        ui.group(|ui| {
            self.targets
                .heading(ui, format!("draft.{id}.title"), "Review map import");
            ui.label(format!(
                "{} · revision {} · {} {}",
                draft.source,
                revision,
                draft.files.len(),
                if draft.files.len() == 1 {
                    "file"
                } else {
                    "files"
                }
            ));
            if draft.applied {
                ui.label("Published to the map library");
            } else if draft.destination_changed {
                ui.label(
                    "The cached map changed. Update the preview to review its current details.",
                );
            } else if let Some(existing) = &draft.existing_map {
                ui.label(format!(
                    "Updates the cached map “{}” by {}",
                    existing.name, existing.author
                ));
                if let Some(url) = &existing.source_url {
                    ui.label(format!("Current source URL {url}"));
                }
            } else if draft.map_id.is_some() {
                ui.label("Adds a new map to the library");
            }
            for issue in &draft.issues {
                ui.label(issue);
            }
            crate::disclosure::section(ui, "Package files and hashes", |ui| {
                egui::ScrollArea::vertical().max_height(180.0).show_rows(
                    ui,
                    20.0,
                    draft.files.len(),
                    |ui, range| {
                        for i in range {
                            let f = &draft.files[i];
                            let key = egui::Id::unique(&f.path).value();
                            ui.monospace(format!("{} · {} bytes · {}", f.path, f.size, f.sha256))
                                .review(
                                    &self.targets,
                                    format!("draft.{id}.file.{key}"),
                                    &f.path,
                                    "row",
                                );
                        }
                    },
                );
            })
            .header_response
            .review(
                &self.targets,
                format!("draft.{id}.files"),
                "Package files and hashes",
                "button",
            );
            ui.horizontal(|ui| {
                ui.label("Main package");
                ui.text_edit_singleline(&mut self.activity.main).review(
                    &self.targets,
                    "draft.main",
                    "Main package",
                    "textbox",
                );
            });
            ui.horizontal(|ui| {
                ui.label("Map name");
                ui.text_edit_singleline(&mut self.activity.name).review(
                    &self.targets,
                    "draft.name",
                    "Map name",
                    "textbox",
                );
            });
            ui.horizontal(|ui| {
                ui.label("Author");
                ui.text_edit_singleline(&mut self.activity.author).review(
                    &self.targets,
                    "draft.author",
                    "Map author",
                    "textbox",
                );
            });
            let changed = Some(&self.activity.main) != draft.main_file.as_ref()
                || self.activity.name != draft.name
                || self.activity.author != draft.author;
            if stale
                && ui
                    .button("Review latest revision")
                    .review(
                        &self.targets,
                        format!("draft.{id}.refresh"),
                        "Review latest revision",
                        "button",
                    )
                    .clicked()
            {
                command = Some(AppCommand::InspectDraft { id: id.clone() });
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        (changed || draft.destination_changed) && !applied && !stale,
                        egui::Button::new("Update preview"),
                    )
                    .review(
                        &self.targets,
                        format!("draft.{id}.edit"),
                        "Update preview",
                        "button",
                    )
                    .clicked()
                {
                    command = Some(AppCommand::EditImport {
                        id: id.clone(),
                        revision,
                        main_file: self.activity.main.clone(),
                        name: self.activity.name.clone(),
                        author: self.activity.author.clone(),
                    });
                }
                if ui
                    .add_enabled(
                        !changed
                            && !applied
                            && !stale
                            && !draft.destination_changed
                            && draft.issues.is_empty(),
                        egui::Button::new("Apply reviewed import"),
                    )
                    .review(
                        &self.targets,
                        format!("draft.{id}.apply"),
                        "Apply reviewed import",
                        "button",
                    )
                    .clicked()
                {
                    command = Some(AppCommand::ApplyImport {
                        id: id.clone(),
                        revision,
                    });
                }
                if ui
                    .add_enabled(!applied && !stale, egui::Button::new("Discard draft"))
                    .review(
                        &self.targets,
                        format!("draft.{id}.discard"),
                        "Discard draft",
                        "button",
                    )
                    .clicked()
                {
                    command = Some(AppCommand::DiscardDraft {
                        id: id.clone(),
                        revision,
                    });
                }
            });
        });
        if let Some(command) = command {
            self.run_operation(command);
        }
    }
}
