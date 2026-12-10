use crate::Host;
pub(crate) use crate::static_files::{asset, index, script};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use rl_protocol::{AppCommand, CONTROL_VERSION, ControlError, ControlRequest, ErrorCode};
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) async fn events(State(host): State<Arc<Host>>) -> Response {
    match host.events.reader() {
        Some(body) => ([(header::CONTENT_TYPE, "application/x-ndjson")], body).into_response(),
        None => StatusCode::TOO_MANY_REQUESTS.into_response(),
    }
}
pub(crate) async fn status(State(host): State<Arc<Host>>) -> Json<Value> {
    Json(json!({"events":host.events.status(),"api_version":CONTROL_VERSION}))
}
pub(crate) async fn call(
    State(host): State<Arc<Host>>,
    input: Result<Json<ControlRequest>, JsonRejection>,
) -> Response {
    let request = match input {
        Ok(Json(request)) => request,
        Err(error @ (JsonRejection::JsonDataError(_) | JsonRejection::JsonSyntaxError(_))) => {
            let invalid = ControlError::new(ErrorCode::Invalid, error.body_text());
            return (error.status(), Json(Err::<Value, _>(invalid))).into_response();
        }
        Err(error) => return error.into_response(),
    };
    let Ok(_slot) = host.commands.try_acquire() else {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(Err::<Value, _>(ControlError::new(
                ErrorCode::Busy,
                "Browser command capacity reached",
            ))),
        )
            .into_response();
    };
    let result = if request.version != CONTROL_VERSION {
        Err(ControlError::new(
            ErrorCode::Incompatible,
            "Unsupported control version",
        ))
    } else if matches!(request.command, AppCommand::Start) {
        host.startup
            .start(&host.profile, &host.events, request.request_id)
            .await
    } else if matches!(request.command, AppCommand::Status) {
        host.profile.call(request.command, request.request_id).await
    } else if matches!(request.command, AppCommand::SetPlacement { .. }) {
        Err(ControlError::new(
            ErrorCode::Forbidden,
            "Window placement belongs to the native desktop",
        ))
    } else {
        // Browser reconnect, polling and ordinary commands all use passive attachment.
        // A deliberately stopped Dev session is started only by an explicit Start.
        match host.profile.invoke_attached(request).await {
            Ok(reply) => reply.result,
            Err(e) => Err(e
                .downcast_ref::<ControlError>()
                .cloned()
                .unwrap_or_else(|| ControlError::new(ErrorCode::Internal, e.to_string()))),
        }
    };
    Json(result).into_response()
}
