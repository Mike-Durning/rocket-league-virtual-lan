//! OS integration; unsafe code remains inside Windows adapters.
mod broker_contract;
mod discovery;
mod engine_client;
mod engine_profile;
pub use engine_client::EngineChannel;
pub use engine_profile::EngineProfile;
mod observation;
mod paths;
mod private_file;
mod secrets;
pub use private_file::write_private_file;
#[cfg(windows)]
mod windows;
pub use broker_contract::*;
pub use discovery::*;
pub use observation::*;
pub use paths::*;
pub use secrets::*;
#[cfg(windows)]
pub use windows::*;

mod logging;
pub use logging::BoundedLog;
