use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    db,
    domain::routine::{Routine, RoutineInput},
    error::AppError,
    services::{self, answer::Answer},
    state::AppState,
};

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<Routine>>, AppError> {
    let mut conn = state.pool.acquire().await?;
    Ok(Json(db::routines::list(&mut conn, state.owner).await?))
}

pub async fn create(
    State(state): State<AppState>,
    Json(input): Json<RoutineInput>,
) -> Result<Json<Answer>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::routines::save(&mut conn, state.owner, None, input, now)
        .await
        .map(Json)
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<RoutineInput>,
) -> Result<Json<Answer>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::routines::save(&mut conn, state.owner, Some(id), input, now)
        .await
        .map(Json)
}

pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::routines::remove(&mut conn, state.owner, id, now).await?;
    Ok(StatusCode::NO_CONTENT)
}
