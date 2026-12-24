use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::model::{
    MsgMode, NewTask, Task, TaskPatch, TaskStatus, valid_duration, valid_priority, valid_title,
};

const MAX_ITEMS: usize = 20;

#[derive(Debug, Error, PartialEq)]
pub enum ContractError {
    #[error("bukan JSON sesuai kontrak")]
    Malformed,
    #[error("terlalu banyak tugas")]
    TooMany,
    #[error("judul tidak sah")]
    Title,
    #[error("durasi tidak sah")]
    Duration,
    #[error("prioritas tidak sah")]
    Priority,
    #[error("nomor tugas tidak dikenal")]
    UnknownTask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    New,
    Duplicate,
    Update,
    Subtask,
    Done,
    Cancel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub action: Action,
    pub task_id: Option<usize>,
    pub parent_id: Option<usize>,
    pub title: Option<String>,
    pub due_at: Option<DateTime<Utc>>,
    pub duration_min: Option<i32>,
    pub priority: Option<i16>,
    pub fixed_start: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reading {
    pub items: Vec<Item>,
    pub question: Option<String>,
    pub reply_mode: Option<MsgMode>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Create(NewTask),
    Update(Uuid, TaskPatch),
    Duplicate(Uuid),
}

pub fn parse(content: &str) -> Result<Reading, ContractError> {
    let mut reading: Reading =
        serde_json::from_str(content.trim()).map_err(|_| ContractError::Malformed)?;
    if reading.items.len() > MAX_ITEMS {
        return Err(ContractError::TooMany);
    }
    reading.question = reading
        .question
        .map(|question| question.trim().to_owned())
        .filter(|question| !question.is_empty());
    Ok(reading)
}

pub fn changes(reading: &Reading, tasks: &[Task]) -> Result<Vec<Change>, ContractError> {
    reading
        .items
        .iter()
        .map(|item| change(item, tasks))
        .collect()
}

pub fn draft(reading: &Reading, tasks: &[Task]) -> Vec<Value> {
    let title_of = |number: Option<usize>| {
        number
            .and_then(|number| number.checked_sub(1))
            .and_then(|index| tasks.get(index))
            .map(|task| task.title.as_str())
    };
    reading
        .items
        .iter()
        .map(|item| {
            json!({
                "action": item.action,
                "tugas": title_of(item.task_id),
                "induk": title_of(item.parent_id),
                "title": item.title,
                "due_at": item.due_at,
                "duration_min": item.duration_min,
                "priority": item.priority,
                "fixed_start": item.fixed_start,
            })
        })
        .collect()
}

fn change(item: &Item, tasks: &[Task]) -> Result<Change, ContractError> {
    if item
        .duration_min
        .is_some_and(|minutes| !valid_duration(minutes))
    {
        return Err(ContractError::Duration);
    }
    if item
        .priority
        .is_some_and(|priority| !valid_priority(priority))
    {
        return Err(ContractError::Priority);
    }
    let title = item
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty());
    if title.is_some_and(|title| !valid_title(title)) {
        return Err(ContractError::Title);
    }
    let title = title.map(str::to_owned);

    Ok(match item.action {
        Action::New | Action::Subtask => Change::Create(NewTask {
            parent_id: match item.action {
                Action::Subtask => Some(resolve(item.parent_id, tasks)?),
                _ => None,
            },
            title: title.ok_or(ContractError::Title)?,
            due_at: item.due_at,
            fixed_start: item.fixed_start,
            duration_min: item.duration_min,
            priority: item.priority,
        }),
        Action::Update => Change::Update(
            resolve(item.task_id, tasks)?,
            TaskPatch {
                title,
                due_at: item.due_at.map(Some),
                fixed_start: item.fixed_start.map(Some),
                duration_min: item.duration_min,
                priority: item.priority,
                status: None,
            },
        ),
        Action::Done => Change::Update(
            resolve(item.task_id, tasks)?,
            TaskPatch::status(TaskStatus::Done),
        ),
        Action::Cancel => Change::Update(
            resolve(item.task_id, tasks)?,
            TaskPatch::status(TaskStatus::Cancelled),
        ),
        Action::Duplicate => Change::Duplicate(resolve(item.task_id, tasks)?),
    })
}

fn resolve(number: Option<usize>, tasks: &[Task]) -> Result<Uuid, ContractError> {
    number
        .and_then(|number| number.checked_sub(1))
        .and_then(|index| tasks.get(index))
        .map(|task| task.id)
        .ok_or(ContractError::UnknownTask)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: u128) -> Task {
        Task {
            id: Uuid::from_u128(id),
            parent_id: None,
            title: "Laporan".to_owned(),
            due_at: None,
            fixed_start: None,
            duration_min: 60,
            priority: 2,
            status: TaskStatus::Active,
            miss_count: 0,
            completed_at: None,
            scheduled_at: None,
        }
    }

    fn single(item: &str) -> Result<Vec<Change>, ContractError> {
        let reading = parse(&format!(r#"{{"items":[{item}],"question":null}}"#))?;
        changes(&reading, &[task(10), task(20)])
    }

    #[test]
    fn contoh_prd_menjadi_tugas_baru() {
        let result = single(
            r#"{"action":"new","task_id":null,"parent_id":null,"title":"Laporan praktikum",
            "due_at":"2026-12-25T23:59:00+07:00","duration_min":120,"priority":2,"fixed_start":null}"#,
        )
        .unwrap();
        let [Change::Create(created)] = result.as_slice() else {
            panic!("harus satu tugas baru");
        };
        assert_eq!(created.title, "Laporan praktikum");
        assert_eq!(
            created.due_at.unwrap().to_rfc3339(),
            "2026-12-25T16:59:00+00:00"
        );
    }

    #[test]
    fn nomor_tugas_dipetakan_ke_id_asli() {
        let result = single(r#"{"action":"done","task_id":2}"#).unwrap();
        assert_eq!(
            result,
            [Change::Update(
                Uuid::from_u128(20),
                TaskPatch::status(TaskStatus::Done)
            )]
        );
    }

    #[test]
    fn nomor_karangan_ditolak() {
        for number in ["0", "3", "null"] {
            let item = format!(r#"{{"action":"cancel","task_id":{number}}}"#);
            assert_eq!(single(&item), Err(ContractError::UnknownTask));
        }
    }

    #[test]
    fn update_tidak_mengosongkan_nilai_yang_tidak_disebut() {
        let result = single(r#"{"action":"update","task_id":1,"duration_min":90}"#).unwrap();
        let [Change::Update(_, patch)] = result.as_slice() else {
            panic!("harus update");
        };
        assert_eq!(patch.due_at, None);
        assert_eq!(patch.title, None);
        assert_eq!(patch.duration_min, Some(90));
    }

    #[test]
    fn nilai_di_luar_batas_ditolak() {
        assert_eq!(
            single(r#"{"action":"new","title":"A","duration_min":0}"#),
            Err(ContractError::Duration)
        );
        assert_eq!(
            single(r#"{"action":"new","title":"A","priority":9}"#),
            Err(ContractError::Priority)
        );
        assert_eq!(
            single(r#"{"action":"new","title":"  "}"#),
            Err(ContractError::Title)
        );
    }

    #[test]
    fn isi_kosong_atau_rusak_ditolak() {
        for content in ["", "   ", "halo", r#"{"items":"x"}"#] {
            assert_eq!(parse(content).unwrap_err(), ContractError::Malformed);
        }
    }
}
