use crate::app::{Companion, Page};
use crate::picking::ReviewTarget;
use eframe::egui;
use rl_protocol::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct LocalPreferences {
    pub theme: AppearanceTheme,
    pub page: Page,
    pub navigation: Vec<String>,
    pub window: Option<WindowPlacement>,
    #[cfg(windows)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outer_size_px: Option<[u32; 2]>,
    #[serde(skip)]
    pub placed: bool,
    #[serde(skip)]
    #[cfg(target_arch = "wasm32")]
    pub saved_view: Option<(Page, AppearanceTheme, Vec<String>)>,
    #[serde(skip)]
    pub last_geometry: Option<(WindowPlacement, std::time::Instant)>,
}
impl Default for LocalPreferences {
    fn default() -> Self {
        Self {
            theme: AppearanceTheme::System,
            page: Page::Play,
            navigation: FrontendSettings::default().navigation,
            window: None,
            #[cfg(windows)]
            outer_size_px: None,
            placed: false,
            #[cfg(target_arch = "wasm32")]
            saved_view: None,
            last_geometry: None,
        }
    }
}
impl LocalPreferences {
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let saved: Self = storage
            .and_then(|s| s.get_string("companion.appearance.v1"))
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let mut nav = saved.navigation.clone();
        nav.sort();
        if nav != ["friends", "maps", "play", "rooms", "settings"] {
            return Self::default();
        }
        saved
    }
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        if let Ok(value) = serde_json::to_string(self) {
            storage.set_string("companion.appearance.v1", value);
        }
    }
    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(match self.theme {
            AppearanceTheme::System => egui::ThemePreference::System,
            AppearanceTheme::Light => egui::ThemePreference::Light,
            AppearanceTheme::Dark => egui::ThemePreference::Dark,
        });
    }
}
pub(crate) fn page(key: &str) -> Option<(Page, &'static str)> {
    Some(match key {
        "play" => (Page::Play, "Play together"),
        "maps" => (Page::Maps, "Map library"),
        "rooms" => (Page::Rooms, "Community rooms"),
        "friends" => (Page::Friends, "Friends"),
        "settings" => (Page::Settings, "Settings & repair"),
        _ => return None,
    })
}
impl Companion {
    pub(crate) fn appearance_panel(&mut self, ui: &mut egui::Ui) {
        self.targets.heading(ui, "appearance.title", "Appearance");
        let mut theme = self.local.theme;
        ui.horizontal(|ui| {
            for (value, name) in [
                (AppearanceTheme::System, "System"),
                (AppearanceTheme::Light, "Light"),
                (AppearanceTheme::Dark, "Dark"),
            ] {
                ui.selectable_value(&mut theme, value, name).review(
                    &self.targets,
                    format!("appearance.theme.{name}"),
                    name,
                    "radio",
                );
            }
        });
        let mut order = self.local.navigation.clone();
        let mut movement = None;
        crate::disclosure::section(ui, "Page order", |ui| {
            for (i, key) in order.iter().enumerate() {
                let label = page(key).unwrap().1;
                ui.horizontal(|ui| {
                    ui.label(label).review(
                        &self.targets,
                        format!("appearance.order.{key}"),
                        label,
                        "rowheader",
                    );
                    if ui
                        .add_enabled(i > 0, egui::Button::new("Move up"))
                        .review(
                            &self.targets,
                            format!("appearance.order.{key}.up"),
                            format!("Move {label} up"),
                            "button",
                        )
                        .clicked()
                    {
                        movement = Some((i, i - 1));
                    }
                    if ui
                        .add_enabled(i + 1 < order.len(), egui::Button::new("Move down"))
                        .review(
                            &self.targets,
                            format!("appearance.order.{key}.down"),
                            format!("Move {label} down"),
                            "button",
                        )
                        .clicked()
                    {
                        movement = Some((i, i + 1));
                    }
                });
            }
        })
        .header_response
        .review(&self.targets, "appearance.order", "Page order", "button");
        if let Some((from, to)) = movement {
            order.swap(from, to);
        }
        if theme != self.local.theme || order != self.local.navigation {
            if self.view.settings.frontend_revision.is_empty() {
                self.local.theme = theme;
                self.local.navigation = order;
                self.local.apply(ui.ctx());
            } else {
                self.send(AppCommand::SetAppearance {
                    revision: self.view.settings.frontend_revision.clone(),
                    theme,
                    navigation: order,
                });
            }
        }
        #[cfg(windows)]
        if ui.button("Reset window size and position").clicked() {
            self.local.window = None;
            self.local.outer_size_px = None;
            self.local.placed = false;
            self.local.last_geometry = None;
            self.update_geometry(ui.ctx());
        }
        for e in [
            &self.view.settings.engine_error,
            &self.view.settings.frontend_error,
        ]
        .into_iter()
        .flatten()
        {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    }
}
