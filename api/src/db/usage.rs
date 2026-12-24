use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ai::{client::MODEL, cost::Usage};

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub struct Totals {
    pub requests: i64,
    pub tokens: i64,
    pub cost_usd: f64,
    pub spent_usd: f64,
}

pub async fn record(
    conn: &mut PgConnection,
    owner: Uuid,
    usage: Usage,
    cost_usd: f64,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into ai_usage (user_id, model, cache_hit, cache_miss, output_tokens, cost_usd)
         values ($1, $2, $3, $4, $5, $6::float8::numeric)",
    )
    .bind(owner)
    .bind(MODEL)
    .bind(usage.cache_hit)
    .bind(usage.cache_miss)
    .bind(usage.output)
    .bind(cost_usd)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn totals(
    conn: &mut PgConnection,
    owner: Uuid,
    since: DateTime<Utc>,
) -> sqlx::Result<Totals> {
    sqlx::query_as(
        "select
            count(*) filter (where created_at >= $2) as requests,
            coalesce(sum(cache_hit + cache_miss + output_tokens)
                filter (where created_at >= $2), 0)::bigint as tokens,
            coalesce(sum(cost_usd) filter (where created_at >= $2), 0)::float8 as cost_usd,
            coalesce(sum(cost_usd), 0)::float8 as spent_usd
         from ai_usage where user_id = $1",
    )
    .bind(owner)
    .bind(since)
    .fetch_one(conn)
    .await
}
