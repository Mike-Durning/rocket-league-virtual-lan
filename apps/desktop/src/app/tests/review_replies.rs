use super::*;
use crate::connection::Reply;
use serde_json::json;

fn inspect(id: &str) -> AppCommand {
    AppCommand::InspectDraft { id: id.into() }
}

fn inspection_reply(id: &str, revision: u64) -> Reply {
    Reply {
        command: inspect(id),
        result: Ok(
            json!({"id":id, "revision":revision, "source":format!("{id}.udk"),
            "name":id, "author":"tester", "main_file":format!("{id}.udk"), "files":[],
            "issues":[], "applied":false}),
        ),
    }
}

pub(super) fn review_text(app: &mut Companion, ctx: &egui::Context) -> String {
    let frame = ctx.run_ui(egui::RawInput::default(), |ui| app.draft_panel(ui));
    let text = frame
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    frame.drop_without_applying_deltas();
    text
}

#[test]
fn terminal_replies_only_close_the_reviewed_draft() {
    let ctx = egui::Context::default();
    let (mut app, _commands) = fixture(&ctx);
    app.run_operation(inspect("second"));
    app.receive_reply(inspection_reply("second", 2));
    let visible = "second.udk · revision 2";
    assert!(review_text(&mut app, &ctx).contains(visible));
    for (id, revision) in [("first", 1), ("second", 1)] {
        let applied = AppCommand::ApplyImport {
            id: id.into(),
            revision,
        };
        app.receive_reply(Reply {
            command: applied,
            result: Ok(json!({"map_id":"published"})),
        });
        assert!(
            review_text(&mut app, &ctx).contains(visible),
            "late apply closed {visible}"
        );
        let discarded = AppCommand::DiscardDraft {
            id: id.into(),
            revision,
        };
        app.receive_reply(Reply {
            command: discarded,
            result: Ok(json!({"discarded":true})),
        });
        assert!(
            review_text(&mut app, &ctx).contains(visible),
            "late discard closed {visible}"
        );
    }
    let apply = AppCommand::ApplyImport {
        id: "second".into(),
        revision: 2,
    };
    app.receive_reply(Reply {
        command: apply,
        result: Ok(json!({"map_id":"second-map"})),
    });
    assert!(!review_text(&mut app, &ctx).contains(visible));
}

#[test]
fn older_inspections_and_conflicts_preserve_the_current_review() {
    let ctx = egui::Context::default();
    let (mut app, commands) = fixture(&ctx);
    app.run_operation(inspect("first"));
    app.run_operation(inspect("second"));
    app.receive_reply(inspection_reply("second", 3));
    app.receive_reply(inspection_reply("first", 1));
    app.receive_reply(inspection_reply("second", 2));
    assert!(review_text(&mut app, &ctx).contains("second.udk · revision 3"));
    assert_eq!(commands.try_iter().count(), 2);

    for (id, revision) in [("first", 1), ("second", 2)] {
        let edit = AppCommand::EditImport {
            id: id.into(),
            revision,
            main_file: "course.udk".into(),
            name: "renamed".into(),
            author: "tester".into(),
        };
        app.receive_reply(Reply {
            command: edit,
            result: Ok(json!({"draft_id":id,"revision":revision+1})),
        });
        let apply = AppCommand::ApplyImport {
            id: id.into(),
            revision,
        };
        app.receive_reply(Reply {
            command: apply,
            result: Err(ControlError::new(ErrorCode::Conflict, "outdated")),
        });
    }
    assert!(
        commands.try_recv().is_err(),
        "an old edit requested a different preview"
    );
    assert!(!review_text(&mut app, &ctx).contains("Review latest revision"));
    let apply = AppCommand::ApplyImport {
        id: "second".into(),
        revision: 3,
    };
    app.receive_reply(Reply {
        command: apply,
        result: Err(ControlError::new(ErrorCode::Conflict, "outdated")),
    });
    assert!(review_text(&mut app, &ctx).contains("Review latest revision"));
}

#[test]
#[ignore = "requires the paired API transcript from browser_contract.py --review-report"]
fn paint_review_after_paired_engine_replies() {
    #[derive(serde::Deserialize)]
    struct Exchange {
        selected: ImportDraft,
        command: AppCommand,
        result: ControlResult,
    }
    let path = std::env::var_os("RLLAN_TEST_REVIEW_REPORT").expect("path to paired API transcript");
    #[derive(serde::Deserialize)]
    struct Report {
        interleaved: Vec<Exchange>,
        destination: super::destination_review::Destination,
    }
    let report: Report = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(report.interleaved.len(), 2);
    let ctx = egui::Context::default();
    let (mut app, commands) = fixture(&ctx);
    for exchange in report.interleaved {
        let inspect = inspect(&exchange.selected.id);
        let visible = format!(
            "{} · revision {}",
            exchange.selected.source, exchange.selected.revision
        );
        app.run_operation(inspect.clone());
        app.receive_reply(Reply {
            command: inspect,
            result: Ok(serde_json::to_value(exchange.selected).unwrap()),
        });
        assert!(review_text(&mut app, &ctx).contains(&visible));
        app.receive_reply(Reply {
            command: exchange.command,
            result: exchange.result,
        });
        assert!(
            review_text(&mut app, &ctx).contains(&visible),
            "terminal reply closed {visible}"
        );
    }
    super::destination_review::exercise(report.destination, &mut app, &ctx, &commands);
}
