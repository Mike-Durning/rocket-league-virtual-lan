use super::{Activity, Companion};
use crate::{app::Page, connection::Reply};
use rl_protocol::{AppCommand, ErrorCode, ImportDraft};
use serde_json::Value;

impl Activity {
    fn visible_draft(&self, id: &str) -> Option<&ImportDraft> {
        self.draft.as_ref().filter(|draft| draft.id == id)
    }

    fn shows_revision(&self, id: &str, revision: u64) -> bool {
        self.visible_draft(id)
            .is_some_and(|draft| draft.revision == revision)
    }

    fn close_revision(&mut self, id: &str, revision: u64) {
        if self.shows_revision(id, revision) {
            self.draft = None;
            self.draft_conflict = false;
            if self.requested_draft.as_deref() == Some(id) {
                self.requested_draft = None;
            }
        }
    }
}

impl Companion {
    pub(crate) fn run_operation(&mut self, command: AppCommand) {
        if let AppCommand::ListJobs { cursor } = command {
            self.request_jobs(cursor);
            return;
        }
        if let AppCommand::InspectDraft { id } | AppCommand::EditImport { id, .. } = &command {
            self.activity.requested_draft = Some(id.clone());
        }
        self.send(command);
    }

    pub(crate) fn receive_reply(&mut self, reply: Reply) {
        if let AppCommand::ListJobs { cursor } = reply.command {
            self.receive_jobs(cursor, reply.result);
            return;
        }
        if let AppCommand::InspectDraft { id } = &reply.command
            && self.activity.requested_draft.as_ref() != Some(id)
        {
            return;
        }
        let result = match reply.result {
            Ok(value) => value,
            Err(error) => {
                match &reply.command {
                    AppCommand::EditImport { id, revision, .. }
                    | AppCommand::ApplyImport { id, revision }
                    | AppCommand::DiscardDraft { id, revision }
                        if error.code == ErrorCode::Conflict
                            && self.activity.shows_revision(id, *revision) =>
                    {
                        self.activity.draft_conflict = true
                    }
                    AppCommand::InspectDraft { id } | AppCommand::EditImport { id, .. }
                        if self.activity.requested_draft.as_ref() == Some(id) =>
                    {
                        self.activity.requested_draft =
                            self.activity.draft.as_ref().map(|d| d.id.clone());
                    }
                    _ => {}
                }
                self.activity.inspected_job_draft = None;
                self.ui_error = Some(error.message);
                return;
            }
        };
        let response = serde_json::to_string_pretty(&result).unwrap_or_default();
        let mut inspected_job_draft = None;
        match reply.command {
            AppCommand::MarkJobRead { .. } => {
                self.request_jobs(self.activity.history.requested.clone())
            }
            AppCommand::GetJob { .. } => {
                inspected_job_draft = result
                    .pointer("/result/draft_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
            }
            AppCommand::StageImport { .. } | AppCommand::DownloadMap { .. } => {
                if let Some(id) = result["draft_id"].as_str() {
                    self.run_operation(AppCommand::InspectDraft { id: id.into() });
                }
            }
            AppCommand::EditImport { id, revision, .. }
                if result["draft_id"].as_str() == Some(&id)
                    && self.activity.requested_draft.as_ref() == Some(&id)
                    && self
                        .activity
                        .visible_draft(&id)
                        .is_none_or(|draft| draft.revision <= revision) =>
            {
                self.run_operation(AppCommand::InspectDraft { id });
            }
            AppCommand::InspectDraft { id } => {
                let Ok(draft) = serde_json::from_value::<ImportDraft>(result) else {
                    return;
                };
                if draft.id != id
                    || self.activity.visible_draft(&id).is_some_and(|visible| {
                        visible.revision > draft.revision || (visible.applied && !draft.applied)
                    })
                {
                    return;
                }
                self.activity.main = draft.main_file.clone().unwrap_or_default();
                self.activity.name = draft.name.clone();
                self.activity.author = draft.author.clone();
                self.activity.draft_conflict = false;
                self.activity.draft = Some(draft);
                self.page = Page::Maps;
            }
            AppCommand::ApplyImport { id, revision } if result["map_id"].is_string() => {
                self.activity.close_revision(&id, revision)
            }
            AppCommand::DiscardDraft { id, revision } if result["discarded"] == true => {
                self.activity.close_revision(&id, revision)
            }
            _ => {}
        }
        self.activity.response = response;
        self.activity.inspected_job_draft = inspected_job_draft;
        self.ui_error = None;
    }
}
