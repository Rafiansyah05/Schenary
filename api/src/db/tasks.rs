use sqlx::PgConnection;
use uuid::Uuid;

use crate::domain::{
    model::{NewTask, Task, TaskPatch, TaskStatus},
    time::Local,
};

pub async fn list(
    conn: &mut PgConnection,
    owner: Uuid,
    status: TaskStatus,
) -> sqlx::Result<Vec<Task>> {
    sqlx::query_as(
        "select id, parent_id, title, due_at, fixed_start, duration_min, priority, status,
                miss_count, completed_at, routine_id, starts_on,
                (select min(b.starts_at) from schedule_blocks b
                 where b.task_id = tasks.id and b.status in ('planned', 'in_progress'))
                    as scheduled_at
         from tasks
         where user_id = $1 and status = $2
         order by completed_at desc nulls last, routine_id is not null, due_at nulls last, priority,
                  created_at
         limit case when $2 = 'active' then 1000 else 200 end",
    )
    .bind(owner)
    .bind(status)
    .fetch_all(conn)
    .await
}

pub async fn find(conn: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<Option<Task>> {
    sqlx::query_as(
        "select id, parent_id, title, due_at, fixed_start, duration_min, priority, status,
                miss_count, completed_at, routine_id, starts_on
         from tasks where id = $1 and user_id = $2",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(conn)
    .await
}

pub async fn insert(conn: &mut PgConnection, owner: Uuid, task: &NewTask) -> sqlx::Result<Task> {
    sqlx::query_as(
        "insert into tasks (user_id, parent_id, title, due_at, fixed_start, duration_min, priority,
                            starts_on, created_at)
         values ($1, $2, $3, $4, $5,
                 coalesce($6, (select default_duration from settings where user_id = $1), 60),
                 coalesce($7, 2::smallint), $8, clock_timestamp())
         returning id, parent_id, title, due_at, fixed_start, duration_min, priority, status,
                   miss_count, completed_at, routine_id, starts_on",
    )
    .bind(owner)
    .bind(task.parent_id)
    .bind(&task.title)
    .bind(task.due_at)
    .bind(task.fixed_start)
    .bind(task.duration_min)
    .bind(task.priority)
    .bind(task.starts_on)
    .fetch_one(conn)
    .await
}

pub async fn patch(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    patch: &TaskPatch,
) -> sqlx::Result<Option<Task>> {
    sqlx::query_as(
        "update tasks set
            title = coalesce($3, title),
            due_at = case when $4 then $5 else due_at end,
            fixed_start = case when $6 then $7 else fixed_start end,
            duration_min = coalesce($8, duration_min),
            priority = coalesce($9, priority),
            status = coalesce($10, status),
            starts_on = case when $11 then $12 else starts_on end,
            completed_at = case
                when $10 is null then completed_at
                when $10 = 'done' then coalesce(completed_at, now())
            end
         where id = $1 and user_id = $2
         returning id, parent_id, title, due_at, fixed_start, duration_min, priority, status,
                   miss_count, completed_at, routine_id, starts_on",
    )
    .bind(id)
    .bind(owner)
    .bind(&patch.title)
    .bind(patch.due_at.is_some())
    .bind(patch.due_at.flatten())
    .bind(patch.fixed_start.is_some())
    .bind(patch.fixed_start.flatten())
    .bind(patch.duration_min)
    .bind(patch.priority)
    .bind(patch.status)
    .bind(patch.starts_on.is_some())
    .bind(patch.starts_on.flatten())
    .fetch_optional(conn)
    .await
}

pub async fn detach(conn: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<Option<Task>> {
    sqlx::query_as(
        "update tasks set routine_id = null, routine_day = null
         where id = $1 and user_id = $2 and status = 'active'
         returning id, parent_id, title, due_at, fixed_start, duration_min, priority, status,
                   miss_count, completed_at, routine_id, starts_on",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(conn)
    .await
}

pub async fn delete(conn: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query("delete from tasks where id = $1 and user_id = $2")
        .bind(id)
        .bind(owner)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn count_miss(
    conn: &mut PgConnection,
    owner: Uuid,
    ids: &[Uuid],
    now: Local,
) -> sqlx::Result<()> {
    sqlx::query(
        "update tasks
         set miss_count = miss_count + 1,
             fixed_start = case when fixed_start > $3 then fixed_start end
         where user_id = $1 and id = any($2)",
    )
    .bind(owner)
    .bind(ids)
    .bind(now)
    .execute(conn)
    .await
    .map(|_| ())
}
