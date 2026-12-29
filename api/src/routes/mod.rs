use std::time::Duration;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderName, HeaderValue, Method, header},
    middleware,
    routing::{get, patch, post, put},
};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::{auth::require_owner, config::ConfigError, state::AppState};

mod events;
mod messages;
mod plan;
mod push;
mod routines;
mod tasks;
mod tts;
mod usage;

const MAX_BODY: usize = 16 * 1024;
const MAX_RECORDING: usize = 3 * 1024 * 1024;

pub fn router(state: AppState) -> Result<Router, ConfigError> {
    let origin: HeaderValue = state
        .allowed_origin
        .parse()
        .map_err(|_| ConfigError::Invalid("ALLOWED_ORIGIN"))?;
    let cors = CorsLayer::new()
        .allow_origin(origin)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static(events::CLIENT_HEADER),
        ])
        .max_age(Duration::from_secs(3600));
    Ok(Router::new()
        .route("/v1/messages/text", post(messages::text))
        .route(
            "/v1/messages/voice",
            post(messages::voice).layer(DefaultBodyLimit::max(MAX_RECORDING)),
        )
        .route("/v1/tasks", get(tasks::list))
        .route("/v1/tasks/{id}", patch(tasks::update).delete(tasks::remove))
        .route("/v1/tasks/{id}/schedule", post(plan::arrange))
        .route(
            "/v1/tasks/{id}/routine",
            post(tasks::repeat).delete(tasks::keep_one),
        )
        .route("/v1/routines", get(routines::list).post(routines::create))
        .route(
            "/v1/routines/{id}",
            put(routines::update).delete(routines::remove),
        )
        .route("/v1/today", get(plan::today))
        .route("/v1/schedule", get(plan::schedule))
        .route("/v1/blocks/{id}/{action}", post(plan::act))
        .route("/v1/settings", get(plan::settings).put(plan::save_settings))
        .route("/v1/timezone", put(plan::save_zone))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            events::announce,
        ))
        .route("/v1/tts", post(tts::speak))
        .route("/v1/usage", get(usage::usage))
        .route("/v1/events", get(events::listen))
        .route(
            "/v1/push/subscriptions",
            post(push::subscribe).delete(push::unsubscribe),
        )
        .layer(middleware::from_fn_with_state(state.clone(), require_owner))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state))
}
