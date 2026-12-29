use serde::Serialize;
use uuid::Uuid;

use crate::domain::{
    model::{MsgMode, Task},
    planner::{Choice, Planner},
    reply,
    scheduler::Problem,
};

#[derive(Debug, Serialize)]
pub struct Answer {
    pub reply: String,
    pub mode: MsgMode,
    pub asking: bool,
    pub tasks: Vec<Task>,
    pub created: Vec<Uuid>,
    pub created_routines: Vec<Uuid>,
    pub stuck: Vec<Stuck>,
}

#[derive(Debug, Serialize)]
pub struct Stuck {
    pub task: Task,
    pub message: String,
    pub needs_hours: bool,
    pub choices: Vec<Choice>,
}

impl Answer {
    pub fn text(reply: impl Into<String>, mode: MsgMode) -> Self {
        Self {
            reply: reply.into(),
            mode,
            asking: false,
            tasks: Vec::new(),
            created: Vec::new(),
            created_routines: Vec::new(),
            stuck: Vec::new(),
        }
    }
}

pub fn stuck(planner: &Planner) -> Vec<Stuck> {
    planner
        .stuck()
        .into_iter()
        .map(|(task, problem)| Stuck {
            message: problem.as_ref().map_or_else(
                || reply::ROOM_AGAIN.to_owned(),
                |problem| reply::capitalize(&reply::problem(problem, task, planner.now())),
            ),
            needs_hours: matches!(
                problem,
                Some(Problem::Deadline | Problem::NoRoom | Problem::Outside { .. })
            ),
            choices: planner.choices(task.id),
            task: task.clone(),
        })
        .collect()
}
