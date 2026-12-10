use crate::Host;
use axum::{
    Json,
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

pub(crate) async fn guard(State(host): State<Arc<Host>>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    if value(headers, header::HOST) != Some(host.authority.as_str()) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    let origin = value(headers, header::ORIGIN);
    if origin.is_some_and(|o| o != host.origin)
        || (request.method() == Method::POST && origin != Some(host.origin.as_str()))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let path = request.uri().path();
    if path.starts_with("/api/") && path != "/api/pair" {
        let cookie = format!(
            "rl_preview_{}={}",
            host.authority.rsplit(':').next().unwrap(),
            host.session
        );
        if !value(headers, header::COOKIE).is_some_and(|s| s.split(';').any(|c| c.trim() == cookie))
        {
            return StatusCode::UNAUTHORIZED.into_response();
        }
    }
    let mut reply = next.run(request).await;
    let h = reply.headers_mut();
    h.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    h.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    h.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    h.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self' https:; img-src 'self' blob: data: https:; object-src 'none'; base-uri 'none'; frame-ancestors 'self'".parse().unwrap());
    reply
}
fn value(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name)?.to_str().ok()
}

#[derive(Deserialize)]
pub(crate) struct Pair {
    token: Uuid,
}
pub(crate) async fn pair(State(host): State<Arc<Host>>, Json(pair): Json<Pair>) -> Response {
    if pair.token != host.pairing {
        return StatusCode::FORBIDDEN.into_response();
    }
    let cookie = format!(
        "rl_preview_{}={}; Path=/api; HttpOnly; SameSite=Strict",
        host.authority.rsplit(':').next().unwrap(),
        host.session
    );
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

pub(crate) struct Credentials {
    pub pairing: Uuid,
    pub session: Uuid,
}
impl Credentials {
    pub fn open(path: Option<&std::path::Path>) -> anyhow::Result<Self> {
        let Some(path) = path else {
            return Ok(Self {
                pairing: Uuid::new_v4(),
                session: Uuid::new_v4(),
            });
        };
        let seed = rl_platform::load_seed(path)?;
        let token = |purpose: &[u8]| {
            use sha2::{Digest, Sha256};
            let digest = Sha256::new()
                .chain_update(purpose)
                .chain_update(seed)
                .finalize();
            Uuid::from_bytes(digest[..16].try_into().expect("SHA-256 digest"))
        };
        Ok(Self {
            pairing: token(b"rl-preview/link/v1"),
            session: token(b"rl-preview/cookie/v1"),
        })
    }
}
