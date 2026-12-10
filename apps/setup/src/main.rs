#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod installed_update;
#[cfg(windows)]
mod native;
fn main() {
    #[cfg(windows)]
    native::run();
}
