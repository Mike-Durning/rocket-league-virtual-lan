use super::*;
#[test]
fn tray_open_is_processed_without_a_render_pass() {
    let ctx = egui::Context::default();
    let (mut app, _commands) = fixture(&ctx);
    let (tx, rx) = std::sync::mpsc::channel();
    app.events = rx;
    tx.send(WindowEvent::Open(String::new())).unwrap();
    let output = ctx.run_logic(&egui::RawInput::default(), |ctx| app.receive(ctx));
    let commands = &output.viewport_commands[&egui::ViewportId::ROOT];
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Visible(true)))
    );
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Focus))
    );
}
