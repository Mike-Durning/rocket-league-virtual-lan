use crate::app::Companion;
use eframe::egui;

impl Companion {
    pub(super) fn update_settings(&self, ui: &mut egui::Ui) {
        self.targets.heading(ui, "settings.updates", "Updates");
        let Ok(Some(publisher)) = rl_protocol::configured_publisher() else {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Publisher trust is unavailable in this build.",
            );
            return;
        };
        if let Some(feed) = publisher.feed_url {
            ui.label(format!("Publisher feed: {feed}"));
            ui.label("Updates download automatically and apply after you close Rocket League and leave the room.");
        } else {
            ui.hyperlink_to(
                "Download the latest MSI",
                "https://github.com/Mike-Durning/rocket-league-virtual-lan/releases",
            );
            ui.label("Install the newer MSI. If you use protected game integration, open Network Setup and choose Apply installed update.");
        }
        ui.label("If startup fails, game integration can return to the previous healthy version.");
    }
}
