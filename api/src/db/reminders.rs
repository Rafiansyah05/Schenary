use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::domain::reminder::Slot;

#[derive(sqlx::FromRow)]
pub struct Upcoming {
    pub block_id: Uuid,
    #[sqlx(flatten)]
    pub slot: Slot,
}

pub struct Planned {
    pub block_id: Uuid,
    pub send_at: DateTime<Utc>,
    pub level: i16,
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Due {
    pub block_id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub send_at: DateTime<Utc>,
}

pub async fn upcoming(
    conn: &mut PgConnection,
    owner: Uuid,
    now: DateTime<Utc>,
) -> sqlx::Result<Vec<Upcoming>> {
    sqlx::query_as(
        "select b.id as block_id, b.starts_at, b.ends_at, t.miss_count,
                case when t.routine_id is null then t.due_at end as due_at,
                exists (select 1 from notifications n
                        where n.user_id = $1 and n.block_id = b.id
                          and n.sent_at is not null) as reminded
         from schedule_blocks b
         join tasks t on t.id = b.task_id
         where b.user_id = $1 and b.status = 'planned' and b.ends_at > $2",
    )
    .bind(owner)
    .bind(now)
    .fetch_all(conn)
    .await
}

pub async fn replace(
    conn: &mut PgConnection,
    owner: Uuid,
    planned: &[Planned],
) -> sqlx::Result<()> {
    sqlx::query("delete from notifications where user_id = $1 and sent_at is null")
        .bind(owner)
        .execute(&mut *conn)
        .await?;
    if planned.is_empty() {
        return Ok(());
    }
    let blocks: Vec<Uuid> = planned.iter().map(|one| one.block_id).collect();
    let times: Vec<DateTime<Utc>> = planned.iter().map(|one| one.send_at).collect();
    let levels: Vec<i16> = planned.iter().map(|one| one.level).collect();
    sqlx::query(
        "insert into notifications (user_id, block_id, send_at, level)
         select $1, * from unnest($2::uuid[], $3::timestamptz[], $4::smallint[])
         on conflict (block_id, send_at) do nothing",
    )
    .bind(owner)
    .bind(blocks)
    .bind(times)
    .bind(levels)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn claim(
    conn: &mut PgConnection,
    owner: Uuid,
    now: DateTime<Utc>,
) -> sqlx::Result<Vec<Due>> {
    sqlx::query_as(
        "with due as (
            select id from notifications
            where user_id = $1 and sent_at is null and not cancelled and send_at <= $2
            order by send_at
            for update skip locked
         )
         update notifications n set sent_at = $2
         from due, schedule_blocks b, tasks t
         where n.id = due.id and b.id = n.block_id and t.id = b.task_id and n.user_id = $1
         returning n.block_id, t.title, b.starts_at, b.ends_at, n.send_at",
    )
    .bind(owner)
    .bind(now)
    .fetch_all(conn)
    .await
}
