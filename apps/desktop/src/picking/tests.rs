use super::*;
#[test]
fn reorder_and_scroll_replace_clipped_regions_under_the_same_record_id() {
    let targets = Targets::default();
    targets.track(true);
    let bounds = |x, y, w, h| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
    targets.begin(bounds(0., 0., 200., 200.));
    let layer = egui::Order::Background;
    targets.record(
        bounds(0., -25., 180., 65.),
        layer,
        "map.a.row",
        "Alpha",
        "group",
    );
    targets.record(
        bounds(0., 50., 180., 65.),
        layer,
        "map.b.row",
        "Beta",
        "group",
    );
    targets.finish();
    let hit = targets.at(0.25, 0.10).unwrap();
    assert_eq!(hit.id, "map.a.row");
    assert_eq!(hit.rect, [0., 0., 0.9, 0.2]);
    targets.begin(bounds(0., 0., 400., 200.));
    targets.record(
        bounds(0., 0., 360., 60.),
        layer,
        "map.b.row",
        "Beta",
        "group",
    );
    targets.record(
        bounds(0., 72., 360., 60.),
        layer,
        "map.a.row",
        "Alpha",
        "group",
    );
    targets.finish();
    assert_eq!(targets.at(0.25, 0.1).unwrap().id, "map.b.row");
    assert_eq!(targets.at(0.25, 0.4).unwrap().id, "map.a.row");
    targets.track(false);
    targets.begin(bounds(0., 0., 400., 200.));
    targets.record(
        bounds(0., 0., 360., 60.),
        layer,
        "map.a.row",
        "Alpha",
        "group",
    );
    targets.finish();
    assert!(targets.at(0.25, 0.1).is_none());
}
#[test]
fn picks_the_smallest_current_visible_widget() {
    let targets = Targets::default();
    targets.track(true);
    let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 200.0));
    let ctx = egui::Context::default();
    targets.begin(view);
    let mut hit = egui::Pos2::ZERO;
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(view),
            ..Default::default()
        },
        |ui| {
            let group = ui.group(|ui| {
                let button = ui.button("Join");
                targets.widget(ui, &button, "room.1.join", "Join room", "button");
                hit = button.rect.center();
            });
            targets.widget(ui, &group.response, "room.1", "Test room", "group");
        },
    )
    .drop_without_applying_deltas();
    targets.finish();
    assert_eq!(
        targets.at(hit.x / 200., hit.y / 200.).unwrap().id,
        "room.1.join"
    );
    targets.begin(view);
    targets.finish();
    assert!(targets.at(hit.x / 200., hit.y / 200.).is_none());
}
