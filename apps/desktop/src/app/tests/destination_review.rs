use super::{review_replies::review_text, *};
use crate::connection::Reply;
use serde_json::json;
use std::sync::mpsc::Receiver;

#[derive(serde::Deserialize)]
pub(super) struct Destination {
    stale: ImportDraft,
    refreshed: ImportDraft,
}

fn click(app: &mut Companion, ctx: &egui::Context, label: &str) {
    let frame = ctx.run_ui(egui::RawInput::default(), |ui| app.draft_panel(ui));
    let position = frame
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + egui::vec2(4., 5.)),
            _ => None,
        })
        .expect(label);
    frame.drop_without_applying_deltas();
    for pressed in [true, false] {
        let events = vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| app.draft_panel(ui),
        )
        .drop_without_applying_deltas();
    }
}

pub(super) fn exercise(
    capture: Destination,
    app: &mut Companion,
    ctx: &egui::Context,
    commands: &Receiver<AppCommand>,
) {
    let Destination { stale, refreshed } = capture;
    let id = &stale.id;
    let _ = commands.try_iter().count();
    app.run_operation(AppCommand::InspectDraft { id: id.clone() });
    app.receive_reply(Reply {
        command: commands.try_recv().unwrap(),
        result: Ok(json!(stale)),
    });
    assert!(review_text(app, ctx).contains("The cached map changed"));
    click(app, ctx, "Apply reviewed import");
    assert!(
        commands.try_recv().is_err(),
        "stale destination allowed Apply"
    );
    click(app, ctx, "Update preview");
    let edit = commands.try_recv().expect("refresh with unchanged fields");
    let AppCommand::EditImport {
        id: edited,
        revision,
        main_file,
        name,
        author,
    } = &edit
    else {
        panic!("{edit:?}")
    };
    assert_eq!((edited, *revision), (id, stale.revision));
    assert_eq!(
        (name, author, Some(main_file)),
        (&stale.name, &stale.author, stale.main_file.as_ref())
    );
    app.receive_reply(Reply {
        command: edit,
        result: Ok(json!({"draft_id":id,"revision":refreshed.revision})),
    });
    let inspect = commands.try_recv().expect("inspect the refreshed draft");
    assert!(matches!(&inspect, AppCommand::InspectDraft { id: requested } if requested == id));
    app.receive_reply(Reply {
        command: inspect,
        result: Ok(json!(refreshed)),
    });
    let prior = refreshed.existing_map.as_ref().unwrap();
    assert!(review_text(app, ctx).contains(&format!(
        "Updates the cached map “{}” by {}",
        prior.name, prior.author
    )));
    click(app, ctx, "Apply reviewed import");
    assert!(
        matches!(commands.try_recv(), Ok(AppCommand::ApplyImport {id: selected, revision})
        if selected == *id && revision == refreshed.revision)
    );
}
