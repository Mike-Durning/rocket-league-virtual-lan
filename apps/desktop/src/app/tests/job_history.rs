use super::annotation_targets::{SIZE, click_operation_panel, paint, text_position};
use super::*;
use crate::connection::Reply;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::mpsc::Receiver;

#[derive(Deserialize)]
struct History {
    oldest_id: String,
    pages: Vec<Value>,
    refreshed: Value,
}

fn history() -> History {
    if let Some(path) = std::env::var_os("RLLAN_TEST_HISTORY_REPORT") {
        return serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    }
    let row = |id: &str, unread| json!({"id":id,"operation":"stage_import","state":"succeeded","unread":unread,"submitted_ms":1});
    History {
        oldest_id: "oldest".into(),
        pages: vec![
            json!({"jobs":[row("newest",true)],"next_cursor":"middle"}),
            json!({"jobs":[row("middle",true)],"next_cursor":"oldest"}),
            json!({"jobs":[row("oldest",true)]}),
        ],
        refreshed: json!({"jobs":[row("oldest",false)]}),
    }
}

fn click(ctx: &egui::Context, app: &mut Companion, id: &str) {
    paint(ctx, app, Companion::operation_panel, vec![]).drop_without_applying_deltas();
    let target = serde_json::to_value(app.targets.lookup(id).expect(id)).unwrap();
    let rect: [f32; 4] = serde_json::from_value(target["rect"].clone()).unwrap();
    let x = rect[0] + rect[2] / 2.;
    let y = rect[1] + rect[3] / 2.;
    let picked = serde_json::to_value(app.targets.at(x, y).expect(id)).unwrap();
    assert_eq!(picked["id"], id);
    click_operation_panel(ctx, app, egui::pos2(x * SIZE.x, y * SIZE.y));
}

fn list_request(commands: &Receiver<AppCommand>, expected: Option<&str>) -> AppCommand {
    let command = commands.try_recv().unwrap();
    assert!(matches!(&command, AppCommand::ListJobs{cursor} if cursor.as_deref()==expected));
    command
}

#[test]
fn inspect_and_mark_older_jobs_from_the_shared_activity_view() {
    let report = history();
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| style.animation_time = 0.);
    let (mut app, commands) = fixture(&ctx);
    app.targets.track(true);
    let frame = paint(&ctx, &mut app, Companion::operation_panel, vec![]);
    let header = text_position(&frame, "Engine operations and jobs");
    frame.drop_without_applying_deltas();
    click_operation_panel(&ctx, &mut app, header);

    let mut cursor = None;
    for page in &report.pages {
        click(
            &ctx,
            &mut app,
            if cursor.is_none() {
                "jobs.recent"
            } else {
                "jobs.older"
            },
        );
        let command = list_request(&commands, cursor);
        app.receive_reply(Reply {
            command,
            result: Ok(page.clone()),
        });
        cursor = page["next_cursor"].as_str();
    }
    assert!(cursor.is_none());
    let oldest = &report.oldest_id;
    click(&ctx, &mut app, &format!("job.{oldest}.inspect"));
    assert!(matches!(commands.try_recv().unwrap(),AppCommand::GetJob{id} if id==*oldest));
    let mark = format!("job.{oldest}.read");
    click(&ctx, &mut app, &mark);
    let command = commands.try_recv().unwrap();
    assert!(matches!(&command, AppCommand::MarkJobRead{id} if id==oldest));

    // A page lookup issued before the mark may still report the job unread.
    let last = report.pages.len() - 1;
    let before = report.pages[last - 1]["next_cursor"].as_str();
    app.run_operation(AppCommand::ListJobs {
        cursor: before.map(str::to_owned),
    });
    let stale = list_request(&commands, before);
    app.receive_reply(Reply {
        command,
        result: Ok(json!({"read":true})),
    });
    app.receive_reply(Reply {
        command: stale,
        result: Ok(report.pages[last].clone()),
    });
    let refresh = list_request(&commands, before);
    app.receive_reply(Reply {
        command: refresh,
        result: Ok(report.refreshed),
    });
    paint(&ctx, &mut app, Companion::operation_panel, vec![]).drop_without_applying_deltas();
    assert!(
        app.targets
            .lookup(&format!("job.{oldest}.inspect"))
            .is_some()
    );
    assert!(app.targets.lookup(&mark).is_none());
    assert!(app.targets.lookup("jobs.older").is_none());

    click(&ctx, &mut app, "jobs.newer");
    let previous = list_request(&commands, report.pages[last - 2]["next_cursor"].as_str());
    app.receive_reply(Reply {
        command: previous,
        result: Ok(report.pages[last - 1].clone()),
    });
    click(&ctx, &mut app, "jobs.recent");
    list_request(&commands, None);
}
