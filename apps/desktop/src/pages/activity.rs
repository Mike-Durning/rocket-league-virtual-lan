use crate::app::Companion;
use crate::picking::ReviewTarget;
use eframe::egui;
use rl_protocol::*;

#[derive(Default)]
pub(crate) struct Activity {
    history: history::JobHistory,
    operation: String,
    args: String,
    response: String,
    inspected_job_draft: Option<String>,
    requested_draft: Option<String>,
    draft_conflict: bool,
    draft: Option<ImportDraft>,
    main: String,
    name: String,
    author: String,
}
impl Companion {
    pub(crate) fn operation_panel(&mut self, ui: &mut egui::Ui) {
        crate::disclosure::section(ui, "Engine operations and jobs", |ui| {
            self.job_history(ui);
            let specs = operations();
            if self.activity.operation.is_empty() {
                self.activity.operation = "status".into();
                self.activity.args = "{}".into();
            }
            egui::ComboBox::from_label("Operation")
                .selected_text(&self.activity.operation)
                .show_ui(ui, |ui| {
                    for spec in specs {
                        ui.selectable_value(
                            &mut self.activity.operation,
                            spec.name.clone(),
                            &spec.name,
                        )
                        .review(
                            &self.targets,
                            format!("jobs.operation.{}", spec.name),
                            &spec.name,
                            "option",
                        );
                    }
                })
                .response
                .review(&self.targets, "jobs.operation", "Operation", "combobox");
            if let Some(spec) = specs.iter().find(|s| s.name == self.activity.operation) {
                ui.label(&spec.description);
                crate::disclosure::section(ui, "Input schema", |ui| {
                    ui.monospace(
                        serde_json::to_string_pretty(&spec.input_schema).unwrap_or_default(),
                    );
                })
                .header_response
                .review(&self.targets, "jobs.schema", "Input schema", "button");
                let label = ui.label("Arguments (JSON)");
                ui.text_edit_multiline(&mut self.activity.args)
                    .review(
                        &self.targets,
                        "jobs.arguments",
                        "Arguments (JSON)",
                        "textbox",
                    )
                    .labelled_by(label.id);
                if ui
                    .button("Run operation")
                    .review(&self.targets, "jobs.run", "Run operation", "button")
                    .clicked()
                {
                    match serde_json::from_str(&self.activity.args)
                        .map_err(|e| e.to_string())
                        .and_then(|v| decode_operation(&spec.name, v).map_err(|e| e.message))
                    {
                        Ok(command) => self.run_operation(command),
                        Err(e) => self.ui_error = Some(e),
                    }
                }
                if !self.activity.response.is_empty() {
                    if let Some(id) = &self.activity.inspected_job_draft
                        && ui
                            .button("Review this import")
                            .review(
                                &self.targets,
                                format!("draft.{id}.review"),
                                "Review this import",
                                "button",
                            )
                            .clicked()
                    {
                        self.run_operation(AppCommand::InspectDraft { id: id.clone() });
                    }
                    ui.monospace(&self.activity.response);
                }
            }
        })
        .header_response
        .review(
            &self.targets,
            "jobs.panel",
            "Engine operations and jobs",
            "button",
        );
    }
}

mod draft;
mod history;
mod replies;
