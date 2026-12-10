use super::*;
fn fixture(ctx: &egui::Context) -> (Companion, std::sync::mpsc::Receiver<AppCommand>) {
    let (engine, commands) = EngineConnection::detached();
    #[cfg(windows)]
    let (_, events) = std::sync::mpsc::channel();
    (
        Companion {
            engine,
            view: AppSnapshot::default(),
            page: Page::Play,
            player: "Tester".into(),
            room_name: "Test room".into(),
            invite_input: "rllan://join/test".into(),
            selected_map: String::new(),
            main_file: String::new(),
            search: String::new(),
            online_maps: false,
            import_path: String::new(),
            server_input: String::new(),
            game_path: String::new(),
            manual_launcher: "steam".into(),
            friend_input: String::new(),
            public_room: false,
            settings: GameSettings::default(),
            previews: Previews::new(ctx.clone()),
            ui_error: None,
            activity: Default::default(),
            local: Default::default(),
            targets: Default::default(),
            #[cfg(windows)]
            events,
        },
        commands,
    )
}
#[test]
fn pages_layout_at_multiple_scales() {
    let ctx = egui::Context::default();
    let (mut app, _commands) = fixture(&ctx);
    for scale in [1.0, 1.5, 2.0] {
        ctx.set_pixels_per_point(scale);
        for page in [
            Page::Play,
            Page::Maps,
            Page::Rooms,
            Page::Friends,
            Page::Settings,
        ] {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100., 740.),
                    )),
                    events: vec![egui::Event::Key {
                        key: egui::Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ui| match page {
                    Page::Play => app.play(ui),
                    Page::Maps => app.maps(ui),
                    Page::Rooms => app.rooms(ui),
                    Page::Friends => app.friends(ui),
                    Page::Settings => app.settings_page(ui),
                },
            );
            let painted = !output.shapes.is_empty();
            output.drop_without_applying_deltas();
            assert!(painted);
        }
    }
}
#[test]
fn click_join_emits_typed_command() {
    let ctx = egui::Context::default();
    let (mut app, commands) = fixture(&ctx);
    let output = ctx.run_ui(egui::RawInput::default(), |ui| app.play(ui));
    let position = output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text().contains("Join and synchronize map") => {
            Some(t.pos + egui::vec2(8., 6.))
        }
        _ => None,
    });
    output.drop_without_applying_deltas();
    let position = position.expect("Join button label");
    for pressed in [true, false] {
        let output = ctx.run_ui(
            egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| app.play(ui),
        );
        output.drop_without_applying_deltas();
    }
    assert!(
        commands
            .try_iter()
            .any(|command| matches!(command, AppCommand::Join { .. }))
    );
}

#[test]
fn tab_moves_focus_between_form_controls() {
    let ctx = egui::Context::default();
    let (mut app, _commands) = fixture(&ctx);
    let output = ctx.run_ui(egui::RawInput::default(), |ui| app.play(ui));
    let position = output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == "Tester" => Some(t.pos + egui::vec2(3., 3.)),
        _ => None,
    });
    output.drop_without_applying_deltas();
    let position = position.expect("Player text field");
    for pressed in [true, false] {
        ctx.run_ui(
            egui::RawInput {
                focused: true,
                events: vec![
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| app.play(ui),
        )
        .drop_without_applying_deltas();
    }
    let first = ctx.memory(|m| m.focused());
    assert!(first.is_some());
    for pressed in [true, false] {
        ctx.run_ui(
            egui::RawInput {
                focused: true,
                events: vec![egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| app.play(ui),
        )
        .drop_without_applying_deltas();
    }
    let next = ctx.memory(|m| m.focused());
    assert!(next.is_some() && next != first);
}

mod annotation_targets;
mod destination_review;
mod job_history;
#[cfg(windows)]
mod lifecycle;
mod offline_preferences;
mod review_replies;
