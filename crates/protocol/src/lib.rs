//! Versioned public contracts. No operating-system effects.
mod app;
mod settings;
pub use settings::*;
mod control;
mod jobs;
mod operations;
pub use control::*;
pub use jobs::*;
pub use operations::*;
mod community;
mod framing;
mod invite;
mod manifest;
mod room;
pub use app::*;
pub use community::*;
pub use framing::*;
pub use invite::*;
pub use manifest::*;
pub use room::*;
pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_CONTROL_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_PLAYERS: usize = 8;

mod release;
pub use release::*;
