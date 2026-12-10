use super::Companion;
use crate::picking::ReviewTarget;
use eframe::egui;
use rl_protocol::{AppCommand, ControlResult, JobPage};

#[derive(Default)]
pub(super) struct JobHistory {
    page: JobPage,
    trail: Vec<String>,
    pub(super) requested: Option<String>,
    loading: bool,
    queued: bool,
}

impl JobHistory {
    fn display(&mut self, cursor: Option<String>, page: JobPage) {
        if let Some(cursor) = cursor {
            if let Some(index) = self.trail.iter().position(|seen| seen == &cursor) {
                self.trail.truncate(index + 1);
            } else {
                if self.page.next_cursor.as_ref() != Some(&cursor) {
                    self.trail.clear();
                }
                self.trail.push(cursor);
            }
        } else {
            self.trail.clear();
        }
        self.page = page;
    }
}

impl Companion {
    pub(super) fn request_jobs(&mut self, cursor: Option<String>) {
        let history = &mut self.activity.history;
        history.requested = cursor.clone();
        if history.loading {
            history.queued = true;
            return;
        }
        history.loading = true;
        self.send(AppCommand::ListJobs { cursor });
    }

    pub(super) fn receive_jobs(&mut self, cursor: Option<String>, result: ControlResult) {
        let history = &mut self.activity.history;
        history.loading = false;
        // A newer navigation or a Mark read acknowledgement takes priority
        // over a list request that was already in flight.
        if std::mem::take(&mut history.queued) {
            let requested = history.requested.clone();
            self.request_jobs(requested);
            return;
        }
        self.activity.inspected_job_draft = None;
        match result.map_err(|err| err.message).and_then(|value| {
            serde_json::from_value::<JobPage>(value).map_err(|err| err.to_string())
        }) {
            Ok(page) => {
                self.activity.response = serde_json::to_string_pretty(&page).unwrap_or_default();
                history.display(cursor, page);
                self.ui_error = None;
            }
            Err(message) => {
                history.requested = history.trail.last().cloned();
                self.ui_error = Some(message);
            }
        }
    }

    pub(super) fn job_history(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Recent jobs")
                .review(&self.targets, "jobs.recent", "Recent jobs", "button")
                .clicked()
            {
                self.request_jobs(None);
            }
            if !self.activity.history.trail.is_empty()
                && ui
                    .button("Newer jobs")
                    .review(&self.targets, "jobs.newer", "Newer jobs", "button")
                    .clicked()
            {
                self.request_jobs(self.activity.history.trail.iter().rev().nth(1).cloned());
            }
            if let Some(cursor) = &self.activity.history.page.next_cursor
                && ui
                    .button("Older jobs")
                    .review(&self.targets, "jobs.older", "Older jobs", "button")
                    .clicked()
            {
                self.request_jobs(Some(cursor.clone()));
            }
        });
        for job in &self.activity.history.page.jobs {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} · {:?}", job.operation, job.state));
                ui.monospace(job.id.split('-').next().unwrap_or(&job.id))
                    .on_hover_text(&job.id);
                if ui
                    .button("Inspect")
                    .review(
                        &self.targets,
                        format!("job.{}.inspect", job.id),
                        "Inspect job",
                        "button",
                    )
                    .clicked()
                {
                    self.send(AppCommand::GetJob { id: job.id.clone() });
                }
                if job.unread
                    && ui
                        .button("Mark read")
                        .review(
                            &self.targets,
                            format!("job.{}.read", job.id),
                            "Mark job read",
                            "button",
                        )
                        .clicked()
                {
                    self.send(AppCommand::MarkJobRead { id: job.id.clone() });
                }
            })
            .response
            .review(
                &self.targets,
                format!("job.{}.row", job.id),
                &job.operation,
                "row",
            );
        }
    }
}
