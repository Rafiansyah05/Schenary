use chrono::{DateTime, Days, NaiveDate, Utc};
use chrono_tz::Tz;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::domain::{
    routine::{DAYS_AHEAD, Occurrence, Routine, RoutineInput},
    time::Local,
};

pub async fn list(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<Vec<Routine>> {
    sqlx::query_as(
        "select id, title, weekdays, month_day, start_time, duration_min, priority
         from routines where user_id = $1
         order by start_time, title",
    )
    .bind(owner)
    .fetch_all(conn)
    .await
}

pub async fn insert(
    conn: &mut PgConnection,
    owner: Uuid,
    input: &RoutineInput,
) -> sqlx::Result<Routine> {
    sqlx::query_as(
        "insert into routines (user_id, title, weekdays, month_day, start_time, duration_min,
                               priority)
         values ($1, $2, $3, $4, $5, $6, $7)
         returning id, title, weekdays, month_day, start_time, duration_min, priority",
    )
    .bind(owner)
    .bind(&input.title)
    .bind(&input.weekdays)
    .bind(input.month_day)
    .bind(input.start_time)
    .bind(input.duration_min)
    .bind(input.priority)
    .fetch_one(conn)
    .await
}

pub async fn update(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    input: &RoutineInput,
) -> sqlx::Result<Option<Routine>> {
    sqlx::query_as(
        "update routines
         set title = $3, weekdays = $4, month_day = $5, start_time = $6, duration_min = $7,
             priority = $8
         where id = $1 and user_id = $2
         returning id, title, weekdays, month_day, start_time, duration_min, priority",
    )
    .bind(id)
    .bind(owner)
    .bind(&input.title)
    .bind(&input.weekdays)
    .bind(input.month_day)
    .bind(input.start_time)
    .bind(input.duration_min)
    .bind(input.priority)
    .fetch_optional(conn)
    .await
}

pub async fn delete(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("delete from routines where id = $1 and user_id = $2 returning title")
        .bind(id)
        .bind(owner)
        .fetch_optional(conn)
        .await
}

pub async fn clear_coming(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    now: Local,
) -> sqlx::Result<()> {
    sqlx::query(
        "delete from tasks t
         where t.user_id = $1 and t.routine_id = $2 and t.status = 'active' and t.due_at > $3
           and not exists (select 1 from schedule_blocks b
                           where b.task_id = t.id and b.status in ('in_progress', 'done', 'missed'))",
    )
    .bind(owner)
    .bind(id)
    .bind(now)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn unfinished(conn: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "select id from tasks t
         where t.user_id = $1 and t.routine_id = $2 and t.status = 'active'
           and not exists (select 1 from schedule_blocks b
                           where b.task_id = t.id and b.status = 'in_progress')",
    )
    .bind(owner)
    .bind(id)
    .fetch_all(conn)
    .await
}

pub async fn is_behind(conn: &mut PgConnection, owner: Uuid, now: Local) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from routines
                        where user_id = $1 and (filled_until is null or filled_until < $2))",
    )
    .bind(owner)
    .bind(last_day(now))
    .fetch_one(conn)
    .await
}

pub async fn fill(
    conn: &mut PgConnection,
    owner: Uuid,
    coming: &[(Uuid, Occurrence)],
    now: Local,
) -> sqlx::Result<()> {
    let routines: Vec<Uuid> = coming.iter().map(|(id, _)| *id).collect();
    let days: Vec<NaiveDate> = coming.iter().map(|(_, one)| one.day).collect();
    let starts: Vec<DateTime<Utc>> = coming.iter().map(|(_, one)| one.starts_at).collect();
    let dues: Vec<DateTime<Utc>> = coming.iter().map(|(_, one)| one.due_at).collect();
    sqlx::query(
        "insert into tasks (user_id, title, duration_min, priority, fixed_start, due_at,
                            routine_id, routine_day, starts_on, created_at)
         select $1, r.title, r.duration_min, r.priority, n.starts_at, n.due_at, r.id, n.day, n.day,
                clock_timestamp()
         from unnest($2::uuid[], $3::date[], $4::timestamptz[], $5::timestamptz[])
              as n(routine_id, day, starts_at, due_at)
         join routines r on r.id = n.routine_id and r.user_id = $1
         on conflict (routine_id, routine_day) where routine_id is not null do nothing",
    )
    .bind(owner)
    .bind(routines)
    .bind(days)
    .bind(starts)
    .bind(dues)
    .execute(&mut *conn)
    .await?;
    sqlx::query("update routines set filled_until = $2 where user_id = $1")
        .bind(owner)
        .bind(last_day(now))
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn expire(conn: &mut PgConnection, owner: Uuid, now: Local) -> sqlx::Result<()> {
    sqlx::query(
        "update tasks t set status = 'cancelled'
         where t.user_id = $1 and t.routine_id is not null and t.status = 'active' and t.due_at <= $2
           and not exists (select 1 from schedule_blocks b
                           where b.task_id = t.id and b.status in ('planned', 'in_progress'))",
    )
    .bind(owner)
    .bind(now)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn change_zone(
    conn: &mut PgConnection,
    owner: Uuid,
    zone: Tz,
    now: Local,
) -> sqlx::Result<()> {
    sqlx::query(
        "update tasks t
         set fixed_start = (t.fixed_start at time zone $2) at time zone $3,
             due_at = (t.due_at at time zone $2) at time zone $3
         where t.user_id = $1 and t.routine_id is not null and t.status = 'active' and t.due_at > $4
           and not exists (select 1 from schedule_blocks b
                           where b.task_id = t.id and b.status = 'in_progress')",
    )
    .bind(owner)
    .bind(now.timezone().name())
    .bind(zone.name())
    .bind(now)
    .execute(conn)
    .await
    .map(|_| ())
}

fn last_day(now: Local) -> NaiveDate {
    now.date_naive() + Days::new(DAYS_AHEAD)
}
