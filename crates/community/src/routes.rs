use crate::{
    Community, auth,
    state::{ApiError, fail},
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    routing::{get, post},
};
use rl_protocol::*;
use std::sync::Arc;
pub fn router(state: Arc<Community>) -> Router {
    Router::new()
        .route("/v1/info", get(info))
        .route("/v1/challenge/{identity}", get(challenge))
        .route(
            "/v1/rooms",
            get(crate::rooms::list).post(crate::rooms::publish),
        )
        .route("/v1/rooms/{id}", post(crate::rooms::remove))
        .route("/v1/profile", post(crate::social::profile))
        .route("/v1/friends", post(crate::social::friends))
        .route("/v1/moderation", post(crate::social::moderate))
        .route("/v1/catalog", get(catalog))
        .route("/v1/discord/start", post(crate::oauth::start))
        .route("/v1/discord/callback", get(crate::oauth::callback))
        .route("/join/{invite}", get(invitation))
        .layer(DefaultBodyLimit::max(MAX_CONTROL_BYTES))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::request_budget::limit,
        ))
        .with_state(state)
}
async fn info(State(s): State<Arc<Community>>) -> Json<ServerInfo> {
    Json(ServerInfo {
        name: s.config.name.clone(),
        version: PROTOCOL_VERSION,
        relay_url: s.config.relay_url.clone(),
        discord_client_id: s.config.discord_client_id.clone(),
    })
}
async fn challenge(
    State(s): State<Arc<Community>>,
    Path(identity): Path<String>,
) -> Result<Json<Challenge>, ApiError> {
    auth::challenge(&s, &identity).map(Json).map_err(fail)
}
async fn catalog(State(s): State<Arc<Community>>) -> Json<Vec<CatalogEntry>> {
    Json(s.config.catalog.clone())
}
async fn invitation(Path(encoded): Path<String>) -> Result<axum::response::Html<String>, ApiError> {
    let invite = RoomInvite::decode(&encoded).map_err(fail)?;
    let url = invite.encode().map_err(fail)?;
    Ok(axum::response::Html(format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width'><title>Join RL LAN room</title><body><h1>Join a custom-map room</h1><p>Open your installed RL LAN Companion.</p><a href='{url}'>Open room in the companion</a></body></html>"
    )))
}
