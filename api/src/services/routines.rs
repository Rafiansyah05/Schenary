use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    answer::Answer,
    plan::{self, Plan, begin, commit, replan},
};
use crate::{
    db,
    domain::{
        model::{MsgMode, TaskPatch, TaskStatus},
        reply::{self, RoutineNote},
        routine::{Routine, RoutineInput},
        scheduler::Problem,
        time::Local,
    },
    error::AppError,
};

const MAX_ROUTINES: usize = 30;

pub async fn save(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Option<Uuid>,
    input: RoutineInput,
    now: Local,
) -> Result<Answer, AppError> {
    let mut tx = begin(conn, owner).await?;
    let note = store(&mut tx, owner, id, input, now).await?;
    let plan = replan(&mut tx, owner, now, |_| {}).await?;
    if never_active(&note, &plan) {
        return Err(AppError::Invalid(reply::OUTSIDE_HOURS));
    }
    commit(tx, owner, now).await?;
    Ok(Answer::text(
        plan.tell(vec![describe(&note, &plan, now)]),
        MsgMode::Text,
    ))
}

pub async fn remove(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    now: Local,
) -> Result<(), AppError> {
    let mut tx = begin(conn, owner).await?;
    stop(&mut tx, owner, id, now).await?;
    replan(&mut tx, owner, now, |_| {}).await?;
    commit(tx, owner, now).await?;
    Ok(())
}

pub async fn store(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Option<Uuid>,
    input: RoutineInput,
    now: Local,
) -> Result<RoutineNote, AppError> {
    let input = input.checked().map_err(AppError::Invalid)?;
    let note = match id {
        Some(id) => {
            let routine = db::routines::update(conn, owner, id, &input)
                .await?
                .ok_or(AppError::RoutineNotFound)?;
            db::routines::clear_coming(conn, owner, id, now).await?;
            RoutineNote::Updated(routine)
        }
        None => {
            if db::routines::list(conn, owner).await?.len() >= MAX_ROUTINES {
                return Err(AppError::Invalid("Rutinitas maksimal 30."));
            }
            RoutineNote::Created(db::routines::insert(conn, owner, &input).await?)
        }
    };
    extend(conn, owner, now).await?;
    Ok(note)
}

pub async fn stop(
    conn: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    now: Local,
) -> Result<RoutineNote, AppError> {
    db::routines::clear_coming(conn, owner, id, now).await?;
    let cancelled = TaskPatch::status(TaskStatus::Cancelled);
    for task in db::routines::unfinished(conn, owner, id).await? {
        db::tasks::patch(conn, owner, task, &cancelled).await?;
        db::plan::close_task(conn, owner, task, None).await?;
    }
    db::routines::delete(conn, owner, id)
        .await?
        .map(RoutineNote::Stopped)
        .ok_or(AppError::RoutineNotFound)
}

pub async fn extend(conn: &mut PgConnection, owner: Uuid, now: Local) -> sqlx::Result<()> {
    db::routines::expire(conn, owner, now).await?;
    let coming: Vec<_> = db::routines::list(conn, owner)
        .await?
        .iter()
        .flat_map(|routine: &Routine| {
            routine
                .coming(now)
                .into_iter()
                .map(|occurrence| (routine.id, occurrence))
        })
        .collect();
    db::routines::fill(conn, owner, &coming, now).await
}

fn never_active(note: &RoutineNote, plan: &Plan) -> bool {
    let (RoutineNote::Created(routine) | RoutineNote::Updated(routine)) = note else {
        return false;
    };
    let mut results = plan
        .planner
        .occurrences(routine.id)
        .filter_map(|task| plan.results.get(&task.id))
        .peekable();
    results.peek().is_some() && results.all(|result| matches!(result, Err(Problem::Outside { .. })))
}

pub fn describe(note: &RoutineNote, plan: &Plan, now: Local) -> String {
    let plan::Plan { planner, results } = plan;
    match note {
        RoutineNote::Stopped(title) => reply::routine_stopped(title),
        RoutineNote::Created(routine) | RoutineNote::Updated(routine) => {
            let first = planner
                .occurrences(routine.id)
                .filter_map(|task| planner.starts_at(task.id))
                .min();
            let mut blocked: Vec<_> = planner
                .occurrences(routine.id)
                .filter_map(|task| Some((task, results.get(&task.id)?.as_ref().err()?)))
                .collect();
            blocked.sort_by_key(|(task, _)| task.due_at);
            let causes: Vec<String> = blocked
                .into_iter()
                .map(|(task, cause)| reply::problem(cause, task, now))
                .collect();
            reply::routine_saved(note, routine, first, &causes, now)
        }
    }
}
