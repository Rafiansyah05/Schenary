use axum::{Json, extract::State};
use serde::Serialize;

use crate::{
    ai::cost::nearly_spent, db, domain::time::month_start, error::AppError, state::AppState,
};

#[derive(Serialize)]
pub struct UsageView {
    requests: i64,
    tokens: i64,
    cost_usd: f64,
    balance_usd: Option<f64>,
    low: bool,
}

pub async fn usage(State(state): State<AppState>) -> Result<Json<UsageView>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let since = month_start(state.now(&mut conn).await?);
    let totals = db::usage::totals(&mut conn, state.owner, since).await?;
    drop(conn);
    let balance_usd = state.ai.balance().await.unwrap_or_else(|cause| {
        tracing::warn!(%cause, "saldo AI gagal dibaca");
        None
    });
    Ok(Json(UsageView {
        requests: totals.requests,
        tokens: totals.tokens,
        cost_usd: totals.cost_usd,
        balance_usd,
        low: balance_usd.is_some_and(|balance| nearly_spent(totals.spent_usd, balance)),
    }))
}
