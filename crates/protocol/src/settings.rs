use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceTheme {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoticeFilter {
    #[default]
    All,
    Completed,
    Failed,
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EngineOptions {
    pub resident: bool,
    pub idle_seconds: u64,
    pub start_tray_only: bool,
    pub notifications: NoticeFilter,
}
impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            resident: true,
            idle_seconds: 60,
            start_tray_only: false,
            notifications: NoticeFilter::All,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrontendSettings {
    pub schema_version: u32,
    pub theme: AppearanceTheme,
    pub navigation: Vec<String>,
    pub window: Option<WindowPlacement>,
}
impl Default for FrontendSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            theme: AppearanceTheme::System,
            navigation: ["play", "maps", "rooms", "friends", "settings"]
                .map(str::to_owned)
                .to_vec(),
            window: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SettingsView {
    pub engine: EngineOptions,
    pub frontend: FrontendSettings,
    pub engine_revision: String,
    pub frontend_revision: String,
    pub engine_error: Option<String>,
    pub frontend_error: Option<String>,
}
