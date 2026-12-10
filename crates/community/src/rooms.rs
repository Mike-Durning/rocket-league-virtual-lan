use crate::{
    Community, auth,
    state::{ApiError, fail, now},
};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
};
use rl_protocol::*;
use std::sync::Arc;
pub(crate) async fn list(
    State(s): State<Arc<Community>>,
) -> Result<Json<Vec<RoomListing>>, ApiError> {
    let time = now();
    let rooms = s
        .store
        .prefix::<RoomListing>("room:")
        .map_err(fail)?
        .into_iter()
        .map(|(_, v)| v)
        .filter(|r| {
            r.visibility == RoomVisibility::Public && time.saturating_sub(r.updated_at) < 45
        })
        .take(1000)
        .collect();
    Ok(Json(rooms))
}
pub(crate) async fn publish(
    State(s): State<Arc<Community>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<RoomListing>, ApiError> {
    let identity = auth::authorize(&s, &headers, "POST", "/v1/rooms", &body).map_err(fail)?;
    let mut room: RoomListing = serde_json::from_slice(&body).map_err(fail)?;
    validate(&room, &identity).map_err(fail)?;
    if let Some(existing) = s
        .store
        .get::<RoomListing>(&format!("room:{}", room.id))
        .map_err(fail)?
        && existing.owner != identity
    {
        return Err(fail("Room belongs to another identity"));
    }
    let owned = s
        .store
        .prefix::<RoomListing>("room:")
        .map_err(fail)?
        .into_iter()
        .filter(|(_, r)| r.owner == identity && now().saturating_sub(r.updated_at) < 45)
        .count();
    if owned >= 4
        && s.store
            .get::<RoomListing>(&format!("room:{}", room.id))
            .map_err(fail)?
            .is_none()
    {
        return Err(fail("Room limit reached"));
    }
    room.owner = identity;
    room.updated_at = now();
    s.store
        .set(&format!("room:{}", room.id), &room)
        .map_err(fail)?;
    Ok(Json(room))
}
fn validate(room: &RoomListing, identity: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        room.name.len() <= 120 && !room.name.trim().is_empty() && room.map_name.len() <= 160,
        "Invalid room metadata"
    );
    anyhow::ensure!(
        room.players > 0 && room.players <= MAX_PLAYERS,
        "Invalid room population"
    );
    room.invite.validate()?;
    anyhow::ensure!(
        room.id == room.invite.room_id && room.invite.endpoint == identity,
        "Room host identity mismatch"
    );
    Ok(())
}
pub(crate) async fn remove(
    State(s): State<Arc<Community>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<bool>, ApiError> {
    let identity =
        auth::authorize(&s, &headers, "POST", &format!("/v1/rooms/{id}"), &body).map_err(fail)?;
    if let Some(r) = s
        .store
        .get::<RoomListing>(&format!("room:{id}"))
        .map_err(fail)?
    {
        if r.owner != identity {
            return Err(fail("Room belongs to another identity"));
        }
        s.store.delete(&format!("room:{id}")).map_err(fail)?;
    }
    Ok(Json(true))
}
