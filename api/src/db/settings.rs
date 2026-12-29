use chrono::NaiveTime;
use chrono_tz::Tz;
use sqlx::{PgConnection, types::Json};
use uuid::Uuid;

use crate::domain::{
    scheduler::{BusyWindow, WorkWindow},
    settings::{Quiet, Settings, VOICE_NAME, Voice},
    time::{DEFAULT_ZONE, Local},
};

#[derive(sqlx::FromRow)]
struct Row {
    onboarded: bool,
    max_daily_min: i32,
    work_hours: Json<Vec<WorkWindow>>,
    busy_times: Json<Vec<BusyWindow>>,
    quiet_enabled: bool,
    quiet_start: NaiveTime,
    quiet_end: NaiveTime,
    voice_rate: i16,
    voice_pitch: i16,
}

pub async fn load(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<(bool, Settings)> {
    let row: Row = sqlx::query_as(
        "select
            s.onboarded_at is not null as onboarded,
            coalesce(s.max_daily_min, 300) as max_daily_min,
            coalesce(s.quiet_enabled, true) as quiet_enabled,
            coalesce(s.quiet_start, '23:00') as quiet_start,
            coalesce(s.quiet_end, '06:00') as quiet_end,
            coalesce(s.voice_rate, (-10)::smallint) as voice_rate,
            coalesce(s.voice_pitch, 0::smallint) as voice_pitch,
            (select coalesce(json_agg(w), '[]'::json) from (
                select weekday, start_time, end_time from work_hours
                where user_id = $1 order by weekday, start_time) w) as work_hours,
            (select coalesce(json_agg(b), '[]'::json) from (
                select label, weekday, start_time, end_time from busy_times
                where user_id = $1 order by label, start_time, weekday) b) as busy_times
         from (select 1) one
         left join settings s on s.user_id = $1",
    )
    .bind(owner)
    .fetch_one(conn)
    .await?;
    Ok((
        row.onboarded,
        Settings {
            max_daily_min: row.max_daily_min,
            work_hours: row.work_hours.0,
            busy_times: row.busy_times.0,
            quiet: Quiet {
                enabled: row.quiet_enabled,
                start: row.quiet_start,
                end: row.quiet_end,
            },
            voice: Voice {
                rate: row.voice_rate,
                pitch: row.voice_pitch,
            },
        },
    ))
}

pub async fn quiet(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<Quiet> {
    let row: Option<(bool, NaiveTime, NaiveTime)> = sqlx::query_as(
        "select quiet_enabled, quiet_start, quiet_end from settings where user_id = $1",
    )
    .bind(owner)
    .fetch_optional(conn)
    .await?;
    Ok(
        row.map_or_else(Quiet::default, |(enabled, start, end)| Quiet {
            enabled,
            start,
            end,
        }),
    )
}

pub async fn zone(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<Tz> {
    let name: Option<String> =
        sqlx::query_scalar("select timezone from settings where user_id = $1")
            .bind(owner)
            .fetch_optional(conn)
            .await?;
    Ok(name
        .and_then(|name| name.parse().ok())
        .unwrap_or(DEFAULT_ZONE))
}

pub async fn set_zone(conn: &mut PgConnection, owner: Uuid, zone: Tz) -> sqlx::Result<()> {
    sqlx::query(
        "insert into settings (user_id, timezone) values ($1, $2)
         on conflict (user_id) do update set timezone = excluded.timezone",
    )
    .bind(owner)
    .bind(zone.name())
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn voice(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<(String, Voice)> {
    let row: Option<(String, i16, i16)> = sqlx::query_as(
        "select voice_name, voice_rate, voice_pitch from settings where user_id = $1",
    )
    .bind(owner)
    .fetch_optional(conn)
    .await?;
    Ok(row.map_or_else(
        || (VOICE_NAME.to_owned(), Voice::default()),
        |(name, rate, pitch)| (name, Voice { rate, pitch }),
    ))
}

pub async fn save(
    conn: &mut PgConnection,
    owner: Uuid,
    settings: &Settings,
    now: Local,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into settings
            (user_id, max_daily_min, onboarded_at, quiet_enabled, quiet_start, quiet_end,
             voice_rate, voice_pitch)
         values ($1, $2, $3, $4, $5, $6, $7, $8)
         on conflict (user_id) do update set
            max_daily_min = excluded.max_daily_min,
            quiet_enabled = excluded.quiet_enabled,
            quiet_start = excluded.quiet_start,
            quiet_end = excluded.quiet_end,
            voice_rate = excluded.voice_rate,
            voice_pitch = excluded.voice_pitch,
            onboarded_at = coalesce(settings.onboarded_at, excluded.onboarded_at)",
    )
    .bind(owner)
    .bind(settings.max_daily_min)
    .bind(now)
    .bind(settings.quiet.enabled)
    .bind(settings.quiet.start)
    .bind(settings.quiet.end)
    .bind(settings.voice.rate)
    .bind(settings.voice.pitch)
    .execute(&mut *conn)
    .await?;
    sqlx::query("delete from work_hours where user_id = $1")
        .bind(owner)
        .execute(&mut *conn)
        .await?;
    sqlx::query("delete from busy_times where user_id = $1")
        .bind(owner)
        .execute(&mut *conn)
        .await?;

    let work = &settings.work_hours;
    let weekdays: Vec<i16> = work.iter().map(|window| window.weekday).collect();
    let starts: Vec<NaiveTime> = work.iter().map(|window| window.start_time).collect();
    let ends: Vec<NaiveTime> = work.iter().map(|window| window.end_time).collect();
    sqlx::query(
        "insert into work_hours (user_id, weekday, start_time, end_time)
         select $1, * from unnest($2::smallint[], $3::time[], $4::time[])",
    )
    .bind(owner)
    .bind(weekdays)
    .bind(starts)
    .bind(ends)
    .execute(&mut *conn)
    .await?;

    let busy = &settings.busy_times;
    if busy.is_empty() {
        return Ok(());
    }
    let labels: Vec<String> = busy.iter().map(|window| window.label.clone()).collect();
    let weekdays: Vec<i16> = busy.iter().map(|window| window.weekday).collect();
    let starts: Vec<NaiveTime> = busy.iter().map(|window| window.start_time).collect();
    let ends: Vec<NaiveTime> = busy.iter().map(|window| window.end_time).collect();
    sqlx::query(
        "insert into busy_times (user_id, label, weekday, start_time, end_time)
         select $1, * from unnest($2::text[], $3::smallint[], $4::time[], $5::time[])",
    )
    .bind(owner)
    .bind(labels)
    .bind(weekdays)
    .bind(starts)
    .bind(ends)
    .execute(conn)
    .await
    .map(|_| ())
}
