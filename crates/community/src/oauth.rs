use crate::{
    Community, auth,
    state::{ApiError, PendingOauth, fail, now},
};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::HeaderMap,
};
use rl_protocol::Profile;
use serde::Deserialize;
use std::sync::Arc;
pub(crate) async fn start(
    State(s): State<Arc<Community>>,
    h: HeaderMap,
    body: Bytes,
) -> Result<Json<String>, ApiError> {
    let identity = auth::authorize(&s, &h, "POST", "/v1/discord/start", &body).map_err(fail)?;
    let client = s
        .config
        .discord_client_id
        .as_ref()
        .ok_or_else(|| fail("Discord is not configured by this community"))?;
    let nonce = hex::encode(rand::random::<[u8; 32]>());
    let mut pending = s.oauth.lock().map_err(|_| fail("OAuth lock poisoned"))?;
    pending.retain(|_, v| v.expires >= now());
    if pending.len() >= 1000 {
        return Err(fail("Too many pending logins"));
    }
    pending.insert(
        nonce.clone(),
        PendingOauth {
            identity,
            expires: now() + 300,
        },
    );
    let mut url = url::Url::parse("https://discord.com/oauth2/authorize").map_err(fail)?;
    url.query_pairs_mut()
        .append_pair("client_id", client)
        .append_pair("response_type", "code")
        .append_pair("scope", "identify")
        .append_pair("state", &nonce)
        .append_pair(
            "redirect_uri",
            &format!(
                "{}/v1/discord/callback",
                s.config.public_url.trim_end_matches('/')
            ),
        );
    Ok(Json(url.to_string()))
}
#[derive(Deserialize)]
pub(crate) struct Callback {
    code: Option<String>,
    state: String,
    error: Option<String>,
}
pub(crate) async fn callback(
    State(s): State<Arc<Community>>,
    Query(q): Query<Callback>,
) -> Result<&'static str, ApiError> {
    let pending = s
        .oauth
        .lock()
        .map_err(|_| fail("OAuth lock poisoned"))?
        .remove(&q.state)
        .ok_or_else(|| fail("Login expired"))?;
    if pending.expires < now() || q.error.is_some() {
        return Err(fail("Login expired or cancelled"));
    }
    let secret = s
        .config
        .discord_client_secret
        .as_ref()
        .ok_or_else(|| fail("Discord secret missing"))?;
    let code = q.code.ok_or_else(|| fail("Missing OAuth code"))?;
    let response = s
        .client
        .post("https://discord.com/api/oauth2/token")
        .form(&[
            (
                "client_id",
                s.config.discord_client_id.as_deref().unwrap_or(""),
            ),
            ("client_secret", secret),
            ("grant_type", "authorization_code"),
            ("code", &code),
            (
                "redirect_uri",
                &format!(
                    "{}/v1/discord/callback",
                    s.config.public_url.trim_end_matches('/')
                ),
            ),
        ])
        .send()
        .await
        .map_err(fail)?
        .error_for_status()
        .map_err(fail)?;
    let token: serde_json::Value = response.json().await.map_err(fail)?;
    let access = token["access_token"]
        .as_str()
        .ok_or_else(|| fail("Invalid Discord response"))?;
    let user: serde_json::Value = s
        .client
        .get("https://discord.com/api/users/@me")
        .bearer_auth(access)
        .send()
        .await
        .map_err(fail)?
        .error_for_status()
        .map_err(fail)?
        .json()
        .await
        .map_err(fail)?;
    let discord_id = user["id"]
        .as_str()
        .ok_or_else(|| fail("Discord identity missing"))?
        .to_string();
    let mut profile = s
        .store
        .get::<Profile>(&format!("profile:{}", pending.identity))
        .map_err(fail)?
        .unwrap_or(Profile {
            identity: pending.identity.clone(),
            name: "Player".into(),
            discord_id: None,
        });
    profile.discord_id = Some(discord_id);
    s.store
        .set(&format!("profile:{}", pending.identity), &profile)
        .map_err(fail)?;
    Ok("Discord linked. You may close this page and return to RL LAN Companion.")
}
