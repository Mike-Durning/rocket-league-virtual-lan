use eframe::egui::{
    Ui,
    accesskit::Action,
    collapsing_header::{CollapsingResponse, CollapsingState},
};

/// Route assistive expand and collapse requests to the same saved state as pointer and keyboard input.
pub(crate) fn section<R>(
    ui: &mut Ui,
    title: &str,
    body: impl FnOnce(&mut Ui) -> R,
) -> CollapsingResponse<R> {
    let section = ui.collapsing(title, body);
    let header = &section.header_response;
    if !header.enabled() {
        return section;
    }
    let ctx = ui.ctx();
    ctx.accesskit_node_builder(header.id, |node| {
        node.add_action(if node.is_expanded() == Some(true) {
            Action::Collapse
        } else {
            Action::Expand
        });
    });
    let mut requested_open = None;
    ctx.input_mut(|input| {
        input.consume_accesskit_action_requests(header.id, |request| {
            requested_open = Some(match request.action {
                Action::Expand => true,
                Action::Collapse => false,
                _ => return false,
            });
            true
        });
    });
    if let Some(open) = requested_open {
        let mut state = CollapsingState::load_with_default_open(ctx, header.id, false);
        state.set_open(open);
        state.store(ctx);
        ctx.request_repaint();
    }
    section
}
