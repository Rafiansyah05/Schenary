use chrono::{DateTime, Utc};
use sqlx::{PgConnection, types::Json};
use uuid::Uuid;

use crate::domain::{
    model::{Block, BlockStatus, Task},
    planner::Planner,
    scheduler::{BusyWindow, Rules, WorkWindow},
    time::day_start,
};

#[derive(sqlx::FromRow)]
struct Row {
    onboarded: bool,
    max_daily_min: i32,
    buffer_min: i32,
    work: Json<Vec<WorkWindow>>,
    busy: Json<Vec<BusyWindow>>,
    tasks: Json<Vec<Task>>,
    blocks: Json<Vec<Block>>,
}

pub async fn lock(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<()> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(owner)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn load(
    conn: &mut PgConnection,
    owner: Uuid,
    now: DateTime<Utc>,
) -> sqlx::Result<Planner> {
    let row: Row = sqlx::query_as(
        "select
            s.onboarded_at is not null as onboarded,
            coalesce(s.max_daily_min, 300) as max_daily_min,
            coalesce(s.buffer_min, 10) as buffer_min,
            (select coalesce(json_agg(w), '[]'::json) from (
                select weekday, start_time, end_time from work_hours
                where user_id = $1) w) as work,
            (select coalesce(json_agg(b), '[]'::json) from (
                select label, weekday, start_time, end_time from busy_times
                where user_id = $1) b) as busy,
            (select coalesce(json_agg(t), '[]'::json) from (
                select id, parent_id, title, due_at, fixed_start, duration_min, priority, status,
                       miss_count, completed_at, routine_id
                from tasks where user_id = $1 and status = 'active'
                order by created_at) t) as tasks,
            (select coalesce(json_agg(k), '[]'::json) from (
                select b.id, b.task_id, t.title, b.starts_at, b.ends_at, b.status, b.snooze_count,
                       t.due_at, t.miss_count
                from schedule_blocks b
                join tasks t on t.id = b.task_id
                where b.user_id = $1
                  and (b.status in ('planned', 'in_progress')
                       or (b.status = 'done' and (t.status = 'active' or b.starts_at >= $2)))
                order by b.starts_at) k) as blocks
         from (select 1) one
         left join settings s on s.user_id = $1",
    )
    .bind(owner)
    .bind(day_start(now))
    .fetch_one(conn)
    .await?;
    let rules = row.onboarded.then(|| Rules {
        work: row.work.0,
        busy: row.busy.0,
        max_daily_min: i64::from(row.max_daily_min),
        buffer_min: i64::from(row.buffer_min),
    });
    Ok(Planner::new(rules, row.tasks.0, row.blocks.0, now))
}

pub async fn save(conn: &mut PgConnection, owner: Uuid, planner: &Planner) -> sqlx::Result<()> {
    if !planner.moved().is_empty() {
        sqlx::query(
            "update schedule_blocks set status = 'moved' where user_id = $1 and id = any($2)",
        )
        .bind(owner)
        .bind(planner.moved())
        .execute(&mut *conn)
        .await?;
    }
    let added = planner.added();
    if added.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = added.iter().map(|block| block.id).collect();
    let tasks: Vec<Uuid> = added.iter().map(|block| block.task_id).collect();
    let starts: Vec<DateTime<Utc>> = added.iter().map(|block| block.starts_at).collect();
    let ends: Vec<DateTime<Utc>> = added.iter().map(|block| block.ends_at).collect();
    sqlx::query(
        "insert into schedule_blocks (id, user_id, task_id, starts_at, ends_at)
         select id, $1, task_id, starts_at, ends_at
         from unnest($2::uuid[], $3::uuid[], $4::timestamptz[], $5::timestamptz[])
              as n(id, task_id, starts_at, ends_at)",
    )
    .bind(owner)
    .bind(ids)
    .bind(tasks)
    .bind(starts)
    .bind(ends)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn between(
    conn: &mut PgConnection,
    owner: Uuid,
    from: DateTime<Utc>,
    until: DateTime<Utc>,
) -> sqlx::Result<Vec<Block>> {
    sqlx::query_as(
        "select b.id, b.task_id, t.title, b.starts_at, b.ends_at, b.status, b.snooze_count,
                       t.due_at, t.miss_count
         from schedule_blocks b
         join tasks t on t.id = b.task_id
         where b.user_id = $1 and b.starts_at >= $2 and b.starts_at < $3
           and b.status not in ('moved', 'cancelled', 'missed')
         order by b.starts_at",
    )
    .bind(owner)
    .bind(from)
    .bind(until)
    .fetch_all(conn)
    .await
}

pub async fn open(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<Vec<Block>> {
    sqlx::query_as(
        "select b.id, b.task_id, t.title, b.starts_at, b.ends_at, b.status, b.snooze_count,
                       t.due_at, t.miss_count
         from schedule_blocks b
         join tasks t on t.id = b.task_id
         where b.user_id = $1 and b.status in ('planned', 'in_progress')
         order by b.starts_at",
    )
    .bind(owner)
    .fetch_all(conn)
    .await
}

pub async fn set_status(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    status: BlockStatus,
) -> sqlx::Result<()> {
    sqlx::query("update schedule_blocks set status = $3 where id = $1 and user_id = $2")
        .bind(id)
        .bind(owner)
        .bind(status)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn postpone(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "update schedule_blocks
         set starts_at = $3, ends_at = $4, status = 'planned', snooze_count = snooze_count + 1
         where id = $1 and user_id = $2",
    )
    .bind(id)
    .bind(owner)
    .bind(starts_at)
    .bind(ends_at)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn close_task(
    conn: &mut PgConnection,
    owner: Uuid,
    task_id: Uuid,
    done_until: Option<DateTime<Utc>>,
) -> sqlx::Result<()> {
    sqlx::query(
        "update schedule_blocks
         set status = case when starts_at <= $3 then 'done' else 'cancelled' end::block_status
         where user_id = $1 and task_id = $2 and status in ('planned', 'in_progress')",
    )
    .bind(owner)
    .bind(task_id)
    .bind(done_until)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn has_missed(
    conn: &mut PgConnection,
    owner: Uuid,
    now: DateTime<Utc>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from schedule_blocks
                        where user_id = $1 and status = 'planned' and ends_at <= $2)",
    )
    .bind(owner)
    .bind(now)
    .fetch_one(conn)
    .await
}

pub async fn mark_missed(
    conn: &mut PgConnection,
    owner: Uuid,
    now: DateTime<Utc>,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "update schedule_blocks set status = 'missed'
         where user_id = $1 and status = 'planned' and ends_at <= $2
         returning task_id",
    )
    .bind(owner)
    .bind(now)
    .fetch_all(conn)
    .await
}
