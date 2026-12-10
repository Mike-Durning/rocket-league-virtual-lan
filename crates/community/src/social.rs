use crate::{
    Community, auth,
    state::{ApiError, fail},
};
use axum::{Json, body::Bytes, extract::State, http::HeaderMap};
use rl_protocol::*;
use std::sync::Arc;
pub(crate) async fn profile(
    State(s): State<Arc<Community>>,
    h: HeaderMap,
    body: Bytes,
) -> Result<Json<Profile>, ApiError> {
    let id = auth::authorize(&s, &h, "POST", "/v1/profile", &body).map_err(fail)?;
    let mut p = s
        .store
        .get::<Profile>(&format!("profile:{id}"))
        .map_err(fail)?
        .unwrap_or(Profile {
            identity: id.clone(),
            name: "Player".into(),
            discord_id: None,
        });
    if let Ok(update) = serde_json::from_slice::<Profile>(&body)
        && !update.name.trim().is_empty()
        && update.name.len() <= 64
        && !update.name.chars().any(char::is_control)
    {
        p.name = update.name;
        s.store.set(&format!("profile:{id}"), &p).map_err(fail)?;
    }
    Ok(Json(p))
}
pub(crate) async fn friends(
    State(s): State<Arc<Community>>,
    h: HeaderMap,
    body: Bytes,
) -> Result<Json<Vec<FriendRecord>>, ApiError> {
    let id = auth::authorize(&s, &h, "POST", "/v1/friends", &body).map_err(fail)?;
    if let Ok(action) = serde_json::from_slice::<FriendAction>(&body) {
        let work = s.clone();
        let actor = id.clone();
        tokio::task::spawn_blocking(move || work.store.friendship(&actor, action))
            .await
            .map_err(fail)?
            .map_err(fail)?;
    }
    Ok(Json(
        s.store
            .prefix::<FriendRecord>(&format!("friend:{id}:"))
            .map_err(fail)?
            .into_iter()
            .map(|(_, v)| v)
            .collect(),
    ))
}
pub(crate) async fn moderate(
    State(s): State<Arc<Community>>,
    h: HeaderMap,
    body: Bytes,
) -> Result<Json<bool>, ApiError> {
    let id = auth::authorize(&s, &h, "POST", "/v1/moderation", &body).map_err(fail)?;
    if !s.config.administrators.contains(&id) {
        return Err((
            axum::http::StatusCode::FORBIDDEN,
            "Operator role required".into(),
        ));
    }
    let action: ModerationAction = serde_json::from_slice(&body).map_err(fail)?;
    if action.identity.len() != 64 || hex::decode(&action.identity).is_err() {
        return Err(fail("Invalid identity"));
    }
    s.store
        .set(&format!("ban:{}", action.identity), &action.banned)
        .map_err(fail)?;
    if action.banned {
        for (key, room) in s.store.prefix::<RoomListing>("room:").map_err(fail)? {
            if room.owner == action.identity {
                s.store.delete(&key).map_err(fail)?;
            }
        }
    }
    Ok(Json(true))
}
