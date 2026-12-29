use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "task_status", rename_all = "snake_case")]
pub enum TaskStatus {
    Active,
    Done,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "msg_mode", rename_all = "snake_case")]
pub enum MsgMode {
    Text,
    Voice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "block_status", rename_all = "snake_case")]
pub enum BlockStatus {
    Planned,
    InProgress,
    Done,
    Missed,
    Moved,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow)]
pub struct Block {
    pub id: Uuid,
    pub task_id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub status: BlockStatus,
    pub snooze_count: i16,
    pub due_at: Option<DateTime<Utc>>,
    pub miss_count: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow)]
pub struct Task {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub due_at: Option<DateTime<Utc>>,
    pub fixed_start: Option<DateTime<Utc>>,
    pub duration_min: i32,
    pub priority: i16,
    pub status: TaskStatus,
    pub miss_count: i32,
    pub completed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    #[sqlx(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
    pub routine_id: Option<Uuid>,
    pub starts_on: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Timing {
    #[serde(rename = "deadline")]
    Deadline,
    #[serde(rename = "tetap")]
    Fixed,
}

impl Task {
    pub fn timing(&self) -> Option<Timing> {
        match (self.due_at, self.starts_on, self.fixed_start) {
            _ if self.routine_id.is_some() => None,
            (Some(_), _, _) => Some(Timing::Deadline),
            (None, None, None) => None,
            _ => Some(Timing::Fixed),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewTask {
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub starts_on: Option<NaiveDate>,
    pub due_at: Option<DateTime<Utc>>,
    pub fixed_start: Option<DateTime<Utc>>,
    pub duration_min: Option<i32>,
    pub priority: Option<i16>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TaskPatch {
    pub title: Option<String>,
    pub starts_on: Option<Option<NaiveDate>>,
    pub due_at: Option<Option<DateTime<Utc>>>,
    pub fixed_start: Option<Option<DateTime<Utc>>>,
    pub duration_min: Option<i32>,
    pub priority: Option<i16>,
    pub status: Option<TaskStatus>,
}

impl TaskPatch {
    pub fn status(status: TaskStatus) -> Self {
        Self {
            status: Some(status),
            ..Self::default()
        }
    }
}

pub fn valid_title(title: &str) -> bool {
    (1..=200).contains(&title.chars().count())
}

pub fn valid_duration(minutes: i32) -> bool {
    (1..=6000).contains(&minutes)
}

pub fn valid_priority(priority: i16) -> bool {
    (1..=3).contains(&priority)
}
