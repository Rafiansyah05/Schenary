use chrono_tz::Tz;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    answer::{Answer, stuck},
    plan::{begin, commit, replan},
    routines,
};
use crate::{
    db,
    domain::{model::MsgMode, reply, settings::Settings, time::Local},
    error::AppError,
};

pub async fn save(
    conn: &mut PgConnection,
    owner: Uuid,
    settings: &Settings,
    now: Local,
) -> Result<Answer, AppError> {
    settings.check().map_err(AppError::Invalid)?;
    let mut tx = begin(conn, owner).await?;
    let (_, before) = db::settings::load(&mut tx, owner).await?;
    db::settings::save(&mut tx, owner, settings, now).await?;
    let plan = replan(&mut tx, owner, now, |planner| {
        if !settings.same_hours(&before) {
            planner.release_movable();
            planner.release_outside();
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

pub async fn save_zone(
    conn: &mut PgConnection,
    owner: Uuid,
    name: &str,
    now: Local,
) -> Result<Tz, AppError> {
    let zone: Tz = name
        .parse()
        .map_err(|_| AppError::Invalid("Zona waktu tidak dikenal."))?;
    if zone == now.timezone() {
        return Ok(zone);
    }
    let mut tx = begin(conn, owner).await?;
    db::settings::set_zone(&mut tx, owner, zone).await?;
    db::routines::change_zone(&mut tx, owner, zone, now).await?;
    let now = now.with_timezone(&zone);
    routines::extend(&mut tx, owner, now).await?;
    replan(&mut tx, owner, now, |planner| {
        planner.release_routines();
        planner.release_outside();
    })
    .await?;
    commit(tx, owner, now).await?;
    Ok(zone)
}
