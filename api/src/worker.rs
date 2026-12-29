use std::time::Duration;

use tokio::time::{MissedTickBehavior, interval};

use crate::{
    error::AppError,
    services::{plan, reminders},
    state::AppState,
};

const EVERY: Duration = Duration::from_secs(15);

pub async fn run(state: AppState) {
    if let Err(cause) = prepare(&state).await {
        tracing::warn!(?cause, "pengingat awal gagal disiapkan");
    }
    let mut timer = interval(EVERY);
    timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        timer.tick().await;
        match tick(&state).await {
            Ok(true) => state.announce(""),
            Ok(false) => {}
            Err(cause) => tracing::warn!(?cause, "pengingat gagal diproses"),
        }
    }
}

async fn prepare(state: &AppState) -> Result<(), AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    let tx = plan::begin(&mut conn, state.owner).await?;
    plan::commit(tx, state.owner, now).await?;
    Ok(())
}

async fn tick(state: &AppState) -> Result<bool, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    reminders::tick(&mut conn, &state.push, &state.changes, state.owner, now).await
}
