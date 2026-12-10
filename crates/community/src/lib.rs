//! Self-hosted community directory, identity and optional relay.
mod auth;
mod config;
mod friendships;
mod oauth;
mod rooms;
mod routes;
mod serving;
mod social;
mod state;
mod store;
pub use config::*;
pub use routes::router;
pub use serving::serve;
pub use state::Community;

mod request_budget;
