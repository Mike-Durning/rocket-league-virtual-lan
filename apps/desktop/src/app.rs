use crate::{connection::EngineConnection, preview::Previews};
use eframe::egui::{self, Color32, RichText};
use rl_protocol::*;
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    #[default]
    Play,
    Maps,
    Rooms,
    Friends,
    Settings,
}
pub struct Companion {
    pub engine: EngineConnection,
    pub view: AppSnapshot,
    pub page: Page,
    pub player: String,
    pub room_name: String,
    pub invite_input: String,
    pub selected_map: String,
    pub main_file: String,
    pub search: String,
    pub online_maps: bool,
    pub import_path: String,
    pub server_input: String,
    pub game_path: String,
    pub manual_launcher: String,
    pub friend_input: String,
    pub public_room: bool,
    pub settings: GameSettings,
    pub previews: Previews,
    pub ui_error: Option<String>,
    pub activity: crate::pages::Activity,
    pub local: crate::appearance::LocalPreferences,
    pub(crate) targets: crate::picking::Targets,
    #[cfg(windows)]
    pub(crate) events: std::sync::mpsc::Receiver<WindowEvent>,
}
#[cfg(windows)]
pub(crate) enum WindowEvent {
    Open(String),
    Close,
}
impl Companion {
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        engine: EngineConnection,
        #[cfg(windows)] events: std::sync::mpsc::Receiver<WindowEvent>,
        invite: String,
    ) -> Self {
        let local = crate::appearance::LocalPreferences::load(cc.storage);
        local.apply(&cc.egui_ctx);
        Self {
            engine,
            view: AppSnapshot {
                status: "Connecting to the engine…".into(),
                ..Default::default()
            },
            page: local.page,
            player: "Player".into(),
            room_name: "Custom map night".into(),
            invite_input: invite,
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
            previews: Previews::new(cc.egui_ctx.clone()),
            ui_error: None,
            activity: Default::default(),
            local,
            targets: Default::default(),
            #[cfg(windows)]
            events,
        }
    }
    pub fn send(&self, command: AppCommand) {
        self.engine.send(command);
    }
    fn receive(&mut self, ctx: &egui::Context) {
        if let Some(view) = self.engine.take() {
            if self.server_input.is_empty() {
                self.server_input = view.server_url.clone();
            }
            if self.selected_map.is_empty()
                && let Some(m) = view.maps.first()
            {
                self.selected_map = m.id.clone();
            }
            if self.game_path.is_empty() {
                self.game_path = view
                    .selected_install
                    .as_ref()
                    .map(|g| g.root.clone())
                    .unwrap_or_default();
            }
            if view.revision > 0 && !view.settings.frontend_revision.is_empty() {
                #[cfg(windows)]
                if self.view.settings.frontend.window != view.settings.frontend.window
                    && self.local.window != view.settings.frontend.window
                    && view.settings.frontend.window.is_some()
                    && (self.view.revision == 0 || self.local.last_geometry.is_none())
                {
                    self.local.window = view.settings.frontend.window.clone();
                    self.local.outer_size_px = None;
                    self.local.placed = false;
                }
                self.local.theme = view.settings.frontend.theme;
                self.local.navigation = view.settings.frontend.navigation.clone();
                self.local.apply(ctx);
            }
            self.view = view;
        }
        for reply in self.engine.replies() {
            self.receive_reply(reply);
        }
        #[cfg(windows)]
        while let Ok(event) = self.events.try_recv() {
            match event {
                WindowEvent::Open(invite) => {
                    if !invite.is_empty() {
                        self.invite_input = invite;
                        self.page = Page::Play;
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                WindowEvent::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
        self.previews.receive(ctx);
    }
}

mod render;

#[cfg(test)]
mod tests;
