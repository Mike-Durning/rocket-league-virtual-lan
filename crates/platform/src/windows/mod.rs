//! Windows-only effects. Each unsafe FFI call documents pointer ownership.
mod broker;
pub(crate) mod broker_client;
mod driver;
pub(crate) mod engine_launch;
pub(crate) mod engine_pipe;
pub use engine_pipe::{engine_listener, is_graphics_client};
mod firewall;
mod ip;
pub(crate) mod native;
pub(crate) mod process;
pub(crate) mod registry;
pub(crate) mod security;
mod service;
mod tap;
mod update_install;
pub use driver::{find_adapter, install_driver};
pub use process::{engine_running, launch_game};
pub use security::{current_sid, protect_directory};
pub use service::{
    install_service, run_broker_worker, run_service, stop_service, uninstall_service,
};
pub use tap::TapDevice;

mod integration;
pub use integration::{
    elevate_setup, open_web_url, register_application, show_error, unregister_application,
};

mod single_instance;
pub use single_instance::{DesktopInstance, DesktopSignal};

mod signature;
pub use signature::verify_authenticode;

mod route_conflicts;

mod uninstall;
pub use uninstall::{delete_after_reboot, remove_companion_adapter};

mod shortcut;

mod user_installation;
pub use user_installation::{installed_client, protected_client_directory, registered_client};
