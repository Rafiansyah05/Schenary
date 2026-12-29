use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{Days, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    db,
    domain::{
        model::Block,
        planner::{Choice, is_overdue},
        settings::Settings,
        time::{Local, instant},
    },
    error::AppError,
    services::{
        self,
        answer::{Answer, Stuck, stuck},
        plan::BlockAction,
    },
    state::AppState,
};

const MAX_DAYS: i64 = 31;

#[derive(Serialize)]
pub struct BlockView {
    #[serde(flatten)]
    block: Block,
    late: bool,
}

#[derive(Serialize)]
pub struct Today {
    current: Option<BlockView>,
    next: Vec<BlockView>,
    stuck: Vec<Stuck>,
}

#[derive(Serialize)]
pub struct SettingsView {
    onboarded: bool,
    timezone: &'static str,
    #[serde(flatten)]
    settings: Settings,
}

#[derive(Deserialize)]
pub struct Range {
    from: NaiveDate,
    to: NaiveDate,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneInput {
    timezone: String,
}

#[derive(Deserialize)]
pub struct ArrangeInput {
    choice: Choice,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionPath {
    Start,
    Done,
    Snooze,
}

impl From<ActionPath> for BlockAction {
    fn from(action: ActionPath) -> Self {
        match action {
            ActionPath::Start => Self::Start,
            ActionPath::Done => Self::Done,
            ActionPath::Snooze => Self::Snooze,
        }
    }
}

fn view(block: Block, now: Local) -> BlockView {
    BlockView {
        late: is_overdue(&block, now),
        block,
    }
}

pub async fn today(State(state): State<AppState>) -> Result<Json<Today>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    let planner = db::plan::load(&mut conn, state.owner, now).await?;
    let overview = planner.overview();
    let views = |blocks: Vec<&Block>| {
        blocks
            .into_iter()
            .map(|block| view(block.clone(), now))
            .collect()
    };
    Ok(Json(Today {
        current: overview.current.map(|block| view(block.clone(), now)),
        next: views(overview.next),
        stuck: stuck(&planner),
    }))
}

pub async fn schedule(
    State(state): State<AppState>,
    Query(range): Query<Range>,
) -> Result<Json<Vec<BlockView>>, AppError> {
    let days = (range.to - range.from).num_days();
    let until = range.to.checked_add_days(Days::new(1));
    let (0..MAX_DAYS, Some(until)) = (days, until) else {
        return Err(AppError::Invalid("Rentang tanggal tidak sah."));
    };
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    let blocks = db::plan::between(
        &mut conn,
        state.owner,
        instant(range.from, NaiveTime::MIN, now.timezone()),
        instant(until, NaiveTime::MIN, now.timezone()),
    )
    .await?;
    Ok(Json(
        blocks.into_iter().map(|block| view(block, now)).collect(),
    ))
}

pub async fn act(
    State(state): State<AppState>,
    Path((id, action)): Path<(Uuid, ActionPath)>,
) -> Result<Json<Answer>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::plan::act(&mut conn, state.owner, id, action.into(), now)
        .await
        .map(Json)
}

pub async fn arrange(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<ArrangeInput>,
) -> Result<Json<Answer>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::plan::arrange(&mut conn, state.owner, id, input.choice, now)
        .await
        .map(Json)
}

pub async fn settings(State(state): State<AppState>) -> Result<Json<SettingsView>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    let (onboarded, settings) = db::settings::load(&mut conn, state.owner).await?;
    Ok(Json(SettingsView {
        onboarded,
        timezone: now.timezone().name(),
        settings,
    }))
}

pub async fn save_settings(
    State(state): State<AppState>,
    Json(input): Json<Settings>,
) -> Result<Json<Answer>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    services::settings::save(&mut conn, state.owner, &input, now)
        .await
        .map(Json)
}

pub async fn save_zone(
    State(state): State<AppState>,
    Json(input): Json<ZoneInput>,
) -> Result<StatusCode, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    let zone = services::settings::save_zone(&mut conn, state.owner, &input.timezone, now).await?;
    state.move_to(zone).await;
    Ok(StatusCode::NO_CONTENT)
}
