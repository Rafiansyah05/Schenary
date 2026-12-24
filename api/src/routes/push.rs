use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;

use crate::{db, error::AppError, push::Subscription, state::AppState};

#[derive(Deserialize)]
pub struct Keys {
    p256dh: String,
    auth: String,
}

#[derive(Deserialize)]
pub struct SubscribeInput {
    endpoint: String,
    keys: Keys,
}

#[derive(Deserialize)]
pub struct UnsubscribeInput {
    endpoint: String,
}

pub async fn subscribe(
    State(state): State<AppState>,
    Json(input): Json<SubscribeInput>,
) -> Result<StatusCode, AppError> {
    let subscription = Subscription {
        endpoint: input.endpoint,
        p256dh: input.keys.p256dh,
        auth: input.keys.auth,
    };
    if !subscription.is_valid() {
        return Err(AppError::Invalid("Perangkat ini tidak didukung."));
    }
    let mut conn = state.pool.acquire().await?;
    db::push::save(&mut conn, state.owner, &subscription).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unsubscribe(
    State(state): State<AppState>,
    Json(input): Json<UnsubscribeInput>,
) -> Result<StatusCode, AppError> {
    let mut conn = state.pool.acquire().await?;
    db::push::delete(&mut conn, state.owner, &[input.endpoint]).await?;
    Ok(StatusCode::NO_CONTENT)
}
