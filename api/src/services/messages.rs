use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    answer::Answer,
    plan::{self, BlockAction},
    routines,
};
use crate::{
    ai::{
        client::{AiClient, ChatMessage},
        contract::{self, Change, ContractError, Reading, RoutineChange},
        cost,
        prompt::{self, Pending},
    },
    db,
    domain::{
        command::{self, Command},
        model::{MsgMode, Task},
        reply::{self, Outcome, RoutineNote},
        time::day_start,
    },
    error::AppError,
};

const MAX_ROUNDS: i16 = 2;
const MAX_ATTEMPTS: usize = 2;

#[derive(Default)]
struct Changes {
    tasks: Vec<Change>,
    routines: Vec<RoutineChange>,
}

pub async fn handle(
    conn: &mut PgConnection,
    ai: &AiClient,
    owner: Uuid,
    text: &str,
    source: MsgMode,
    now: DateTime<Utc>,
) -> Result<Answer, AppError> {
    let context = db::messages::load_context(conn, owner, text).await?;
    let default_mode = context.reply_mode.unwrap_or(source);

    if let Some(command) = command::parse(text) {
        let answer = run_command(conn, owner, command, default_mode, now).await?;
        record(conn, owner, now, (source, text), &answer).await?;
        return Ok(answer);
    }

    let tasks = context.tasks.0;
    let habits = context.routines.0;
    let round = context.pending_round.unwrap_or(0) + 1;
    let may_ask = round <= MAX_ROUNDS;
    let pending = context
        .pending_question
        .zip(context.pending_draft)
        .map(|(question, draft)| Pending { question, draft });
    let messages = prompt::build(
        text,
        now,
        &tasks,
        &habits,
        &context.history.0,
        pending.as_ref(),
        may_ask,
    );
    let resolve = |mut reading: Reading| {
        reading.question = reading.question.filter(|_| may_ask);
        if reading.question.is_some() {
            return Ok((reading, Changes::default()));
        }
        let changes = Changes {
            tasks: contract::changes(&reading, &tasks)?,
            routines: contract::routine_changes(&reading, &habits)?,
        };
        Ok((reading, changes))
    };
    let (reading, changes) = match read(conn, ai, owner, &messages, resolve, now).await {
        Err(AppError::Unread(_)) if pending.is_some() => {
            db::messages::resolve_pending(conn, owner).await?;
            return Box::pin(handle(conn, ai, owner, text, source, now)).await;
        }
        result => result?,
    };
    let mode = reading.reply_mode.unwrap_or(default_mode);

    let mut tx = plan::begin(conn, owner).await?;
    if pending.is_some() {
        db::messages::resolve_pending(&mut tx, owner).await?;
    }
    let answer = match reading.question.as_deref() {
        Some(question) => {
            let draft = json!({
                "pesan": text,
                "items": contract::draft(&reading, &tasks),
                "routines": reading.routines,
            });
            db::messages::ask(&mut tx, owner, question, &draft, round).await?;
            Answer {
                asking: true,
                ..Answer::text(question, mode)
            }
        }
        None => {
            let changed = apply(&mut tx, owner, &tasks, changes.tasks, now).await?;
            let notes = apply_routines(&mut tx, owner, changes.routines, now).await?;
            let plan = plan::replan(&mut tx, owner, now, |planner| {
                for (_, after) in &changed {
                    if let Some(before) = tasks.iter().find(|task| task.id == after.id) {
                        plan::release_changed(planner, before, after);
                    }
                }
            })
            .await?;
            let mut sentences = Vec::with_capacity(notes.len() + 1);
            if notes.is_empty() || !changed.is_empty() {
                sentences.push(reply::compose(&changed, &plan.results, now));
            }
            sentences.extend(
                notes
                    .iter()
                    .map(|note| routines::describe(note, &plan, now)),
            );
            let answer = Answer {
                created_routines: notes.iter().filter_map(created).collect(),
                ..Answer::text(plan.tell(sentences), mode)
            };
            plan.finish(answer, &changed)
        }
    };
    record(&mut tx, owner, now, (source, text), &answer).await?;
    plan::commit(tx, owner, now).await?;
    Ok(answer)
}

async fn record(
    conn: &mut PgConnection,
    owner: Uuid,
    now: DateTime<Utc>,
    asked: (MsgMode, &str),
    answer: &Answer,
) -> sqlx::Result<()> {
    db::messages::record_exchange(conn, owner, now, asked, (answer.mode, &answer.reply)).await
}

async fn run_command(
    conn: &mut PgConnection,
    owner: Uuid,
    command: Command,
    mode: MsgMode,
    now: DateTime<Utc>,
) -> Result<Answer, AppError> {
    Ok(match command {
        Command::ReplyMode(chosen) => {
            db::messages::set_reply_mode(conn, owner, chosen).await?;
            Answer::text(reply::mode_changed(chosen), chosen)
        }
        Command::Done => Answer::text(
            plan::act_on_active(conn, owner, BlockAction::Done, now).await?,
            mode,
        ),
        Command::Snooze => Answer::text(
            plan::act_on_active(conn, owner, BlockAction::Snooze, now).await?,
            mode,
        ),
        Command::AgendaToday => Answer::text(agenda(conn, owner, now, now).await?, mode),
        Command::AgendaTomorrow => Answer::text(
            agenda(conn, owner, day_start(now) + Duration::days(1), now).await?,
            mode,
        ),
    })
}

async fn agenda(
    conn: &mut PgConnection,
    owner: Uuid,
    day: DateTime<Utc>,
    now: DateTime<Utc>,
) -> sqlx::Result<String> {
    let planner = db::plan::load(conn, owner, now).await?;
    Ok(reply::agenda(&planner.on_day(day), now))
}

async fn read(
    conn: &mut PgConnection,
    ai: &AiClient,
    owner: Uuid,
    messages: &[ChatMessage],
    resolve: impl Fn(Reading) -> Result<(Reading, Changes), ContractError>,
    now: DateTime<Utc>,
) -> Result<(Reading, Changes), AppError> {
    let mut cause = ContractError::Malformed;
    for _ in 0..MAX_ATTEMPTS {
        let completion = ai
            .complete(messages)
            .await
            .map_err(|error| AppError::Ai(error.to_string()))?;
        let spent = cost::usd(completion.usage, now);
        db::usage::record(conn, owner, completion.usage, spent).await?;
        let parsed = contract::parse(&completion.content).and_then(&resolve);
        match parsed {
            Ok(result) => return Ok(result),
            Err(error) => cause = error,
        }
    }
    Err(AppError::Unread(cause))
}

async fn apply_routines(
    conn: &mut PgConnection,
    owner: Uuid,
    changes: Vec<RoutineChange>,
    now: DateTime<Utc>,
) -> Result<Vec<RoutineNote>, AppError> {
    let mut notes = Vec::with_capacity(changes.len());
    for change in changes {
        notes.push(match change {
            RoutineChange::Save(id, input) => routines::store(conn, owner, id, input, now).await?,
            RoutineChange::Stop(id) => routines::stop(conn, owner, id, now).await?,
        });
    }
    Ok(notes)
}

fn created(note: &RoutineNote) -> Option<Uuid> {
    match note {
        RoutineNote::Created(routine) => Some(routine.id),
        _ => None,
    }
}

async fn apply(
    conn: &mut PgConnection,
    owner: Uuid,
    known: &[Task],
    changes: Vec<Change>,
    now: DateTime<Utc>,
) -> Result<Vec<(Outcome, Task)>, AppError> {
    let mut results = Vec::with_capacity(changes.len());
    for change in changes {
        let result = match change {
            Change::Create(task) => (
                Outcome::Created,
                db::tasks::insert(conn, owner, &task).await?,
            ),
            Change::Update(id, patch) => {
                let task = plan::change(conn, owner, lookup(known, id)?, &patch, now).await?;
                (Outcome::of(patch.status), task)
            }
            Change::Duplicate(id) => (Outcome::Duplicate, lookup(known, id)?.clone()),
        };
        results.push(result);
    }
    Ok(results)
}

fn lookup(tasks: &[Task], id: Uuid) -> Result<&Task, AppError> {
    tasks
        .iter()
        .find(|task| task.id == id)
        .ok_or(AppError::NotFound)
}
