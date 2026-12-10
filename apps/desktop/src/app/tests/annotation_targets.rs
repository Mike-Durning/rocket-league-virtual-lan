use super::*;

pub(super) const SIZE: egui::Vec2 = egui::vec2(1100., 740.);

pub(super) fn paint(
    ctx: &egui::Context,
    app: &mut Companion,
    screen: fn(&mut Companion, &mut egui::Ui),
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport),
            events,
            ..Default::default()
        },
        |ui| {
            app.targets.begin(viewport);
            screen(app, ui);
            app.targets.finish();
        },
    )
}

pub(super) fn text_position(frame: &egui::FullOutput, label: &str) -> egui::Pos2 {
    frame
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect(label)
}

fn assert_pick(app: &Companion, position: egui::Pos2, id: &str, name: &str, role: &str) {
    let target = app
        .targets
        .at(position.x / SIZE.x, position.y / SIZE.y)
        .expect(id);
    let hit = serde_json::to_value(target).unwrap();
    assert_eq!(hit["id"], id);
    assert_eq!(hit["name"], name);
    assert_eq!(hit["role"], role);
}

pub(super) fn click_operation_panel(ctx: &egui::Context, app: &mut Companion, pos: egui::Pos2) {
    for pressed in [true, false] {
        let click = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        paint(
            ctx,
            app,
            Companion::operation_panel,
            vec![egui::Event::PointerMoved(pos), click],
        )
        .drop_without_applying_deltas();
    }
}

#[test]
fn every_page_heading_has_its_own_target() {
    let ctx = egui::Context::default();
    let (mut app, _commands) = fixture(&ctx);
    app.targets.track(true);
    for (screen, text, id) in [
        (
            Companion::play as fn(&mut Companion, &mut egui::Ui),
            "Play custom maps together",
            "play.title",
        ),
        (Companion::maps, "Map library", "maps.title"),
        (Companion::rooms, "Community rooms", "rooms.title"),
        (Companion::friends, "Friends & Discord", "friends.title"),
        (
            Companion::settings_page,
            "Settings & repair",
            "settings.title",
        ),
    ] {
        let frame = paint(&ctx, &mut app, screen, vec![]);
        assert_pick(&app, text_position(&frame, text), id, text, "heading");
        frame.drop_without_applying_deltas();
    }
}

#[test]
fn operation_editor_and_controls_are_separately_pickable() {
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| style.animation_time = 0.);
    let (mut app, _commands) = fixture(&ctx);
    app.targets.track(true);
    let screen = Companion::operation_panel;
    let title = "Engine operations and jobs";
    let frame = paint(&ctx, &mut app, screen, vec![]);
    let header = text_position(&frame, title);
    assert_pick(&app, header, "jobs.panel", title, "button");
    frame.drop_without_applying_deltas();
    click_operation_panel(&ctx, &mut app, header);
    let frame = paint(&ctx, &mut app, screen, vec![]);
    for (painted, id, name, role) in [
        ("status", "jobs.operation", "Operation", "combobox"),
        ("Input schema", "jobs.schema", "Input schema", "button"),
        ("{}", "jobs.arguments", "Arguments (JSON)", "textbox"),
        ("Run operation", "jobs.run", "Run operation", "button"),
    ] {
        assert_pick(&app, text_position(&frame, painted), id, name, role);
    }
    let menu = text_position(&frame, "status");
    frame.drop_without_applying_deltas();
    click_operation_panel(&ctx, &mut app, menu);
    let frame = paint(&ctx, &mut app, screen, vec![]);
    assert_pick(
        &app,
        text_position(&frame, "get_settings"),
        "jobs.operation.get_settings",
        "get_settings",
        "option",
    );
    frame.drop_without_applying_deltas();
}
