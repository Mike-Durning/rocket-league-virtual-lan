#![cfg(any(windows, target_arch = "wasm32"))]
mod app;
mod appearance;
mod connection;
mod disclosure;
#[cfg(windows)]
mod geometry;
#[cfg(windows)]
mod native_connection;
mod pages;
mod picking;
#[cfg(windows)]
mod preview;
mod renderer;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod tray_badge;
#[cfg(windows)]
mod window;
#[cfg(windows)]
pub use shell::run_native;
#[cfg(target_arch = "wasm32")]
#[path = "web_preview.rs"]
mod preview;
#[cfg(target_arch = "wasm32")]
mod web;

mod setup_screen;
#[cfg(windows)]
pub use renderer::configure;
pub use setup_screen::{SetupAction, SetupScreen};
