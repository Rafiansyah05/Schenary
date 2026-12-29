use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Deserializer};
use uuid::Uuid;

use crate::{
    db,
    domain::{
        model::{Task, TaskPatch, TaskStatus, valid_duration, valid_priority, valid_title},
        routine::RoutineInput,
    },
    error::AppError,
    services::{self, answer::Answer},
    state::AppState,
};

#[derive(Deserialize)]
pub struct ListQuery {
    status: TaskStatus,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchInput {
    title: Option<String>,
    #[serde(default, deserialize_with = "present")]
    starts_on: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "present")]
    due_at: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "present")]
    fixed_start: Option<Option<DateTime<Utc>>>,
    duration_min: Option<i32>,
    priority: Option<i16>,
    status: Option<TaskStatus>,
}

fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

impl TryFrom<PatchInput> for TaskPatch {
    type Error = AppError;

    fn try_from(input: PatchInput) -> Result<Self, AppError> {
        let title = input.title.map(|title| title.trim().to_owned());
        if title.as_deref().is_some_and(|title| !valid_title(title)) {
            return Err(AppError::Invalid("Judul harus 1 sampai 200 huruf."));
        }
        if input
            .duration_min
            .is_some_and(|minutes| !valid_duration(minutes))
        {
            return Err(AppError::Invalid("Durasi tidak sah."));
        }
        if input
            .priority
            .is_some_and(|priority| !valid_priority(priority))
        {
            return Err(AppError::Invalid("Prioritas tidak sah."));
        }
        Ok(Self {
            title,
            starts_on: input.starts_on,
            due_at: input.due_at,
            fixed_start: input.fixed_start,
            duration_min: input.duration_min,
            priority: input.priority,
            status: input.status,
        })
    }
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Task>>, AppError> {
    let mut conn = state.pool.acquire().await?;
    Ok(Json(
        db::tasks::list(&mut conn, state.owner, query.status).await?,
    ))
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<PatchInput>,
) -> Result<Json<Answer>, AppError> {
    let patch = TaskPatch::try_from(input)?;
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::plan::update(&mut conn, state.owner, id, &patch, now)
        .await
        .map(Json)
}

pub async fn repeat(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<RoutineInput>,
) -> Result<Json<Answer>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::routines::repeat(&mut conn, state.owner, id, input, now)
        .await
        .map(Json)
}

pub async fn keep_one(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<PatchInput>,
) -> Result<Json<Answer>, AppError> {
    let patch = TaskPatch::try_from(input)?;
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::routines::keep_one(&mut conn, state.owner, id, &patch, now)
        .await
        .map(Json)
}

pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::plan::remove(&mut conn, state.owner, id, now).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(body: &str) -> Result<TaskPatch, AppError> {
        serde_json::from_str::<PatchInput>(body).unwrap().try_into()
    }

    #[test]
    fn deadline_null_menghapus_dan_absen_membiarkan() {
        assert_eq!(patch(r#"{"due_at":null}"#).unwrap().due_at, Some(None));
        assert_eq!(patch(r#"{"title":"A"}"#).unwrap().due_at, None);
    }

    #[test]
    fn judul_kosong_ditolak() {
        assert!(patch(r#"{"title":"   "}"#).is_err());
    }
}
