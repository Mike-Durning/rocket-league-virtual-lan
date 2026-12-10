//! Background engine. UI and packet forwarding have separate execution paths.
mod activity;
mod automation;
mod commands;
mod community_client;
mod configuration;
mod control;
mod discord;
mod downloads;
mod jobs;
mod lifecycle;
mod preferences;
mod runtime;
mod service;
mod serving;
mod workers;
pub use service::run;

mod http;

mod discord_ipc;
mod stats;

mod game_installs;

mod network_diagnostics;

mod map_import;
