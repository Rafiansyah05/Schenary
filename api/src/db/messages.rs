use chrono::Duration;
use serde_json::Value;
use sqlx::{PgConnection, types::Json};
use uuid::Uuid;

use crate::{
    ai::prompt::PastMessage,
    domain::{
        model::{MsgMode, Task},
        routine::Routine,
        time::Local,
    },
};

const ROUTINE_DAYS: i64 = 7;

#[derive(sqlx::FromRow)]
pub struct Context {
    pub reply_mode: Option<MsgMode>,
    pub tasks: Json<Vec<Task>>,
    pub routines: Json<Vec<Routine>>,
    pub history: Json<Vec<PastMessage>>,
    pub pending_question: Option<String>,
    pub pending_draft: Option<Value>,
    pub pending_round: Option<i16>,
}

pub async fn load_context(
    conn: &mut PgConnection,
    owner: Uuid,
    text: &str,
    now: Local,
) -> sqlx::Result<Context> {
    sqlx::query_as(
        "select
            (select reply_mode from settings where user_id = $1) as reply_mode,
            (select coalesce(json_agg(t), '[]'::json) from (
                select id, parent_id, title, due_at, fixed_start, duration_min, priority, status,
                       miss_count, completed_at, routine_id, starts_on,
                       (select min(b.starts_at) from schedule_blocks b
                        where b.task_id = tasks.id and b.status in ('planned', 'in_progress'))
                           as scheduled_at
                from tasks
                where user_id = $1 and status = 'active'
                  and (routine_id is null or due_at < $3)
                order by extensions.word_similarity(title, $2) desc, routine_id is not null,
                         due_at nulls last
                limit 20) t) as tasks,
            (select coalesce(json_agg(r), '[]'::json) from (
                select id, title, weekdays, month_day, start_time, duration_min, priority
                from routines where user_id = $1
                order by start_time, title) r) as routines,
            (select coalesce(json_agg(m order by m.created_at), '[]'::json) from (
                select role, content, created_at from messages
                where user_id = $1 order by created_at desc limit 4) m) as history,
            c.question as pending_question,
            c.draft as pending_draft,
            c.round as pending_round
         from (select 1) one
         left join lateral (
            select question, draft, round from clarifications
            where user_id = $1 and not resolved
            order by created_at desc limit 1) c on true",
    )
    .bind(owner)
    .bind(text)
    .bind(now + Duration::days(ROUTINE_DAYS))
    .fetch_one(conn)
    .await
}

pub async fn record_exchange(
    conn: &mut PgConnection,
    owner: Uuid,
    now: Local,
    asked: (MsgMode, &str),
    answered: (MsgMode, &str),
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into messages (user_id, role, mode, content, created_at)
         values ($1, 'user', $2, $3, $4), ($1, 'assistant', $5, $6, $7)",
    )
    .bind(owner)
    .bind(asked.0)
    .bind(asked.1)
    .bind(now)
    .bind(answered.0)
    .bind(answered.1)
    .bind(now + Duration::milliseconds(1))
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn resolve_pending(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<()> {
    sqlx::query("update clarifications set resolved = true where user_id = $1 and not resolved")
        .bind(owner)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn ask(
    conn: &mut PgConnection,
    owner: Uuid,
    question: &str,
    draft: &Value,
    round: i16,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into clarifications (user_id, question, draft, round) values ($1, $2, $3, $4)",
    )
    .bind(owner)
    .bind(question)
    .bind(draft)
    .bind(round)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn set_reply_mode(
    conn: &mut PgConnection,
    owner: Uuid,
    mode: MsgMode,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into settings (user_id, reply_mode) values ($1, $2)
         on conflict (user_id) do update set reply_mode = excluded.reply_mode",
    )
    .bind(owner)
    .bind(mode)
    .execute(conn)
    .await
    .map(|_| ())
}
