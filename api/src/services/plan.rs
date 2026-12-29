use sqlx::{Acquire, PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::{
    answer::{Answer, Stuck, stuck},
    reminders, routines,
};
use crate::{
    db,
    domain::{
        model::{Block, BlockStatus, MsgMode, Task, TaskPatch, TaskStatus},
        planner::{Choice, Planner, Results, is_open},
        reply::{self, Outcome},
        routine,
        scheduler::Problem,
        time::{Local, day_in},
    },
    error::AppError,
};

const MAX_SNOOZE: i16 = 2;

pub struct Plan {
    pub planner: Planner,
    pub results: Results,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockAction {
    Start,
    Done,
    Snooze,
}

pub async fn begin<'a>(
    conn: &'a mut PgConnection,
    owner: Uuid,
) -> sqlx::Result<Transaction<'a, Postgres>> {
    let mut tx = conn.begin().await?;
    db::plan::lock(&mut tx, owner).await?;
    Ok(tx)
}

pub async fn commit(
    mut tx: Transaction<'_, Postgres>,
    owner: Uuid,
    now: Local,
) -> sqlx::Result<()> {
    reminders::sync(&mut tx, owner, now).await?;
    tx.commit().await
}

pub async fn replan(
    conn: &mut PgConnection,
    owner: Uuid,
    now: Local,
    release: impl FnOnce(&mut Planner),
) -> sqlx::Result<Plan> {
    let mut planner = db::plan::load(conn, owner, now).await?;
    release(&mut planner);
    let results = planner.fill();
    db::plan::save(conn, owner, &planner).await?;
    Ok(Plan { planner, results })
}

impl Plan {
    pub fn tell(&self, mut sentences: Vec<String>) -> String {
        sentences.extend(reply::shifted(&self.planner.shifted(), self.planner.now()));
        sentences.join(" ")
    }

    pub fn finish(&self, answer: Answer, changed: &[(Outcome, Task)]) -> Answer {
        let concerns = |id: Uuid| changed.iter().any(|(_, task)| task.id == id);
        let blocked: Vec<Stuck> = stuck(&self.planner)
            .into_iter()
            .filter(|stuck| concerns(stuck.task.id))
            .collect();
        let tasks = changed
            .iter()
            .map(|(_, task)| task)
            .filter(|task| task.status == TaskStatus::Active)
            .filter(|task| blocked.iter().all(|stuck| stuck.task.id != task.id))
            .map(|task| Task {
                scheduled_at: self.planner.starts_at(task.id),
                ..task.clone()
            })
            .collect();
        Answer {
            tasks,
            created: changed
                .iter()
                .filter(|(outcome, _)| *outcome == Outcome::Created)
                .map(|(_, task)| task.id)
                .collect(),
            stuck: blocked,
            ..answer
        }
    }
}

pub async fn change(
    conn: &mut PgConnection,
    owner: Uuid,
    before: &Task,
    patch: &TaskPatch,
    now: Local,
) -> Result<Task, AppError> {
    let patch = follow_start(before, patch, now);
    let after = db::tasks::patch(conn, owner, before.id, &patch)
        .await?
        .ok_or(AppError::NotFound)?;
    match after.status {
        TaskStatus::Done => db::plan::close_task(conn, owner, after.id, Some(now.to_utc())).await?,
        TaskStatus::Cancelled => db::plan::close_task(conn, owner, after.id, None).await?,
        TaskStatus::Active => {}
    }
    Ok(after)
}

fn follow_start(before: &Task, patch: &TaskPatch, now: Local) -> TaskPatch {
    let zone = now.timezone();
    let starts_at = patch.fixed_start.unwrap_or(before.fixed_start);
    let minutes = patch.duration_min.unwrap_or(before.duration_min);
    let due_at = match (before.routine_id, starts_at) {
        (None, _) => patch.due_at,
        (Some(_), None) => None,
        (Some(_), Some(starts_at)) => Some(Some(routine::due_at(starts_at, minutes, zone))),
    };
    let moved_to = before
        .starts_on
        .and(patch.fixed_start.flatten())
        .map(|start| Some(day_in(start, zone)));
    TaskPatch {
        due_at,
        starts_on: patch.starts_on.or(moved_to),
        ..patch.clone()
    }
}

pub fn release_changed(planner: &mut Planner, before: &Task, after: &Task) {
    let retimed = before.fixed_start != after.fixed_start
        || before.starts_on != after.starts_on
        || before.duration_min != after.duration_min;
    let overdue = before.due_at != after.due_at
        && after
            .due_at
            .is_some_and(|due| planner.ends_after(after.id, due));
    if retimed || overdue {
        planner.release(after.id);
    }
}

pub async fn update(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    patch: &TaskPatch,
    now: Local,
) -> Result<Answer, AppError> {
    let mut tx = begin(conn, owner).await?;
    let before = db::tasks::find(&mut tx, owner, id)
        .await?
        .ok_or(AppError::NotFound)?;
    settle(tx, owner, &before, patch, Vec::new(), now).await
}

pub async fn settle(
    mut tx: Transaction<'_, Postgres>,
    owner: Uuid,
    before: &Task,
    patch: &TaskPatch,
    notes: Vec<String>,
    now: Local,
) -> Result<Answer, AppError> {
    let after = change(&mut tx, owner, before, patch, now).await?;
    let plan = replan(&mut tx, owner, now, |planner| {
        release_changed(planner, before, &after);
    })
    .await?;
    let outside = matches!(
        plan.results.get(&after.id),
        Some(Err(Problem::Outside { .. }))
    );
    if outside && patch.fixed_start.flatten().is_some() {
        return Err(AppError::Invalid(reply::OUTSIDE_HOURS));
    }
    commit(tx, owner, now).await?;
    let changed = [(Outcome::of(patch.status), after)];
    let mut sentences = vec![reply::compose(&changed, &plan.results, now)];
    sentences.extend(notes);
    let text = plan.tell(sentences);
    Ok(plan.finish(Answer::text(text, MsgMode::Text), &changed))
}

pub async fn remove(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    now: Local,
) -> Result<(), AppError> {
    let mut tx = begin(conn, owner).await?;
    let task = db::tasks::find(&mut tx, owner, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if task.routine_id.is_some() {
        let skipped = TaskPatch::status(TaskStatus::Cancelled);
        change(&mut tx, owner, &task, &skipped, now).await?;
    } else {
        db::tasks::delete(&mut tx, owner, id).await?;
    }
    replan(&mut tx, owner, now, |_| {}).await?;
    commit(tx, owner, now).await?;
    Ok(())
}

pub async fn arrange(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    choice: Choice,
    now: Local,
) -> Result<Answer, AppError> {
    let mut tx = begin(conn, owner).await?;
    let mut planner = db::plan::load(&mut tx, owner, now).await?;
    let task = planner.task(id).cloned().ok_or(AppError::NotFound)?;
    if planner.starts_at(id).is_some() {
        return Err(AppError::Stale);
    }
    let arrangement = planner
        .arrange(id, choice)
        .map_err(|_| AppError::Invalid("Pilihan ini sudah tidak bisa dipakai."))?;
    if choice == Choice::AnyTime {
        let patch = TaskPatch {
            fixed_start: Some(None),
            starts_on: task
                .starts_on
                .or(task.fixed_start.map(|start| day_in(start, now.timezone())))
                .map(Some),
            ..TaskPatch::default()
        };
        db::tasks::patch(&mut tx, owner, id, &patch).await?;
    }
    db::plan::save(&mut tx, owner, &planner).await?;
    commit(tx, owner, now).await?;
    let text = reply::arranged(&task.title, &arrangement, now);
    Ok(Answer {
        tasks: vec![Task {
            scheduled_at: planner.starts_at(id),
            ..task
        }],
        ..Answer::text(text, MsgMode::Text)
    })
}

pub async fn act(
    conn: &mut PgConnection,
    owner: Uuid,
    block_id: Uuid,
    action: BlockAction,
    now: Local,
) -> Result<Answer, AppError> {
    let mut tx = begin(conn, owner).await?;
    let open = db::plan::open(&mut tx, owner).await?;
    let block = open
        .iter()
        .find(|block| block.id == block_id)
        .ok_or(AppError::Stale)?;
    let text = match action {
        BlockAction::Start => start(&mut tx, owner, block, &open).await?,
        BlockAction::Done => done(&mut tx, owner, block, &open, now).await?,
        BlockAction::Snooze => snooze(&mut tx, owner, block, now).await?,
    };
    commit(tx, owner, now).await?;
    Ok(Answer::text(text, MsgMode::Text))
}

pub async fn keep_up(
    conn: &mut PgConnection,
    owner: Uuid,
    now: Local,
) -> sqlx::Result<Option<Vec<Task>>> {
    let behind = db::routines::is_behind(conn, owner, now).await?;
    if !behind && !db::plan::has_missed(conn, owner, now).await? {
        return Ok(None);
    }
    let mut tx = begin(conn, owner).await?;
    let missed = db::plan::mark_missed(&mut tx, owner, now).await?;
    if missed.is_empty() && !behind {
        return Ok(None);
    }
    db::tasks::count_miss(&mut tx, owner, &missed, now).await?;
    routines::extend(&mut tx, owner, now).await?;
    let plan = replan(&mut tx, owner, now, |_| {}).await?;
    commit(tx, owner, now).await?;
    Ok(Some(
        plan.planner
            .stuck()
            .into_iter()
            .map(|(task, _)| task)
            .filter(|task| missed.contains(&task.id))
            .cloned()
            .collect(),
    ))
}

pub async fn act_on_active(
    conn: &mut PgConnection,
    owner: Uuid,
    action: BlockAction,
    now: Local,
) -> Result<String, AppError> {
    let planner = db::plan::load(conn, owner, now).await?;
    let Some(block) = planner.active() else {
        return Ok(reply::NOTHING_ACTIVE.to_owned());
    };
    match act(conn, owner, block.id, action, now).await {
        Ok(answer) => Ok(answer.reply),
        Err(AppError::Invalid(message)) => Ok(message.to_owned()),
        Err(error) => Err(error),
    }
}

async fn start(
    conn: &mut PgConnection,
    owner: Uuid,
    block: &Block,
    open: &[Block],
) -> Result<String, AppError> {
    if open
        .iter()
        .any(|other| other.status == BlockStatus::InProgress && other.id != block.id)
    {
        return Err(AppError::Invalid("Selesaikan dulu yang sedang dikerjakan."));
    }
    db::plan::set_status(conn, owner, block.id, BlockStatus::InProgress).await?;
    Ok(format!("{} dimulai.", block.title))
}

async fn done(
    conn: &mut PgConnection,
    owner: Uuid,
    block: &Block,
    open: &[Block],
    now: Local,
) -> Result<String, AppError> {
    db::plan::set_status(conn, owner, block.id, BlockStatus::Done).await?;
    let next = open
        .iter()
        .filter(|other| {
            other.task_id == block.task_id && other.id != block.id && is_open(other.status)
        })
        .map(|other| other.starts_at)
        .min();
    if next.is_none() {
        let patch = TaskPatch::status(TaskStatus::Done);
        db::tasks::patch(conn, owner, block.task_id, &patch).await?;
    }
    replan(conn, owner, now, |_| {}).await?;
    Ok(reply::block_done(&block.title, next, now))
}

async fn snooze(
    conn: &mut PgConnection,
    owner: Uuid,
    block: &Block,
    now: Local,
) -> Result<String, AppError> {
    if block.snooze_count >= MAX_SNOOZE {
        return Err(AppError::Invalid(
            "Udah ditunda dua kali. Kerjakan, selesaikan, atau ubah jamnya.",
        ));
    }
    let span = db::plan::load(conn, owner, now)
        .await?
        .later(block)
        .ok_or(AppError::Invalid(
            "Tidak ada waktu kosong sebelum deadline.",
        ))?;
    db::plan::postpone(conn, owner, block.id, span.starts_at, span.ends_at).await?;
    Ok(reply::postponed(&block.title, span.starts_at, now))
}
