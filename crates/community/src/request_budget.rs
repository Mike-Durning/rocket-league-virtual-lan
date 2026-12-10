use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;
pub(crate) async fn limit(
    State(state): State<Arc<crate::Community>>,
    request: Request,
    next: Next,
) -> Response {
    let Ok(_permit) = state.requests.clone().try_acquire_owned() else {
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "Community is busy; retry shortly",
        )
            .into_response();
    };
    next.run(request).await
}
