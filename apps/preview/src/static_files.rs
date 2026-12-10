use crate::Host;
use axum::{
    body::Body,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use std::{
    path::{Component, PathBuf},
    sync::Arc,
};
use tokio_util::io::ReaderStream;

pub(crate) async fn index() -> Html<&'static str> {
    Html(include_str!("../web/index.html"))
}
pub(crate) async fn script(Path(name): Path<String>) -> Response {
    let (mime, body) = match name.as_str() {
        "review.mjs" => ("text/javascript", include_str!("../web/review.mjs")),
        "transport.mjs" => ("text/javascript", include_str!("../web/transport.mjs")),
        "thumbnail.mjs" => ("text/javascript", include_str!("../web/thumbnail.mjs")),
        "preview.css" => ("text/css", include_str!("../web/preview.css")),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(header::CONTENT_TYPE, mime)], body).into_response()
}
pub(crate) async fn asset(State(host): State<Arc<Host>>, Path(name): Path<String>) -> Response {
    let requested = PathBuf::from(&name);
    if requested
        .components()
        .any(|p| !matches!(p, Component::Normal(_)))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mime = match requested.extension().and_then(|e| e.to_str()) {
        Some("js" | "mjs") => "text/javascript",
        Some("wasm") => "application/wasm",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let path = match tokio::fs::canonicalize(host.assets.join(&requested)).await {
        Ok(path) => path,
        // Older wasm-bindgen bundles contain just the bindings and module.
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound && name == "companion-entry.js" =>
        {
            return (
                [(header::CONTENT_TYPE, mime)],
                include_str!("../web/paired-entry.js"),
            )
                .into_response();
        }
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };
    if !path.starts_with(&host.assets) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(file) = tokio::fs::File::open(path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !meta.is_file() {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [
            (header::CONTENT_TYPE, mime.to_owned()),
            (header::CONTENT_LENGTH, meta.len().to_string()),
        ],
        Body::from_stream(ReaderStream::with_capacity(file, 64 * 1024)),
    )
        .into_response()
}
