//! Signed release staging, independent launch recovery and installation.
mod installation;
mod launcher;
mod managed;
mod staging;
mod switch;
pub use installation::*;
pub use launcher::*;
pub use managed::managed;
pub use staging::*;

#[cfg(windows)]
mod manual;
#[cfg(windows)]
pub use manual::apply_installed_update;

#[cfg(windows)]
mod uninstall_files;

mod installation_payload;

#[cfg(windows)]
mod repair_service;
