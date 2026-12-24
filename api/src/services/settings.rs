use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    answer::{Answer, stuck},
    plan::{begin, commit, replan},
};
use crate::{
    db,
    domain::{model::MsgMode, reply, settings::Settings},
    error::AppError,
};

pub async fn save(
    conn: &mut PgConnection,
    owner: Uuid,
    settings: &Settings,
    now: DateTime<Utc>,
) -> Result<Answer, AppError> {
    settings.check().map_err(AppError::Invalid)?;
    let mut tx = begin(conn, owner).await?;
    let (_, before) = db::settings::load(&mut tx, owner).await?;
    db::settings::save(&mut tx, owner, settings, now).await?;
    let plan = replan(&mut tx, owner, now, |planner| {
        if !settings.same_hours(&before) {
            planner.release_movable();
        }
    })
    .await?;
    commit(tx, owner, now).await?;
    let stuck = stuck(&plan.planner);
    Ok(Answer {
        reply: reply::settings_saved(stuck.len()),
        stuck,
        ..Answer::text(String::new(), MsgMode::Text)
    })
}
