use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::{
    model::{
        MsgMode, NewTask, Task, TaskPatch, TaskStatus, Timing, valid_duration, valid_priority,
        valid_title,
    },
    routine::{DEFAULT_MINUTES, DEFAULT_PRIORITY, Routine, RoutineInput, RoutinePatch},
    time::{day_end, day_in},
};

const MAX_ITEMS: usize = 20;
const MONTHLY_START: NaiveTime = NaiveTime::from_hms_opt(9, 0, 0).unwrap();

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
    #[error("rutinitas tidak sah")]
    Routine,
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
    #[serde(rename = "jenis")]
    pub timing: Option<Timing>,
    pub starts_on: Option<NaiveDate>,
    pub due_at: Option<DateTime<Utc>>,
    pub duration_min: Option<i32>,
    pub priority: Option<i16>,
    pub fixed_start: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutineAction {
    New,
    Update,
    Stop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutineItem {
    pub action: RoutineAction,
    pub routine_id: Option<usize>,
    pub title: Option<String>,
    pub weekdays: Option<Vec<i16>>,
    pub month_day: Option<i16>,
    pub start_time: Option<NaiveTime>,
    pub duration_min: Option<i32>,
    pub priority: Option<i16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reading {
    pub items: Vec<Item>,
    #[serde(default)]
    pub routines: Vec<RoutineItem>,
    pub question: Option<String>,
    pub reply_mode: Option<MsgMode>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Create(NewTask),
    Update(Uuid, TaskPatch),
    Duplicate(Uuid),
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoutineChange {
    Save(Option<Uuid>, RoutineInput),
    Stop(Uuid),
}

pub fn parse(content: &str) -> Result<Reading, ContractError> {
    let mut reading: Reading =
        serde_json::from_str(content.trim()).map_err(|_| ContractError::Malformed)?;
    if reading.items.len() + reading.routines.len() > MAX_ITEMS {
        return Err(ContractError::TooMany);
    }
    reading.question = reading
        .question
        .map(|question| question.trim().to_owned())
        .filter(|question| !question.is_empty());
    Ok(reading)
}

pub fn changes(reading: &Reading, tasks: &[Task], zone: Tz) -> Result<Vec<Change>, ContractError> {
    reading
        .items
        .iter()
        .map(|item| change(item, tasks, zone))
        .collect()
}

pub fn routine_changes(
    reading: &Reading,
    routines: &[Routine],
) -> Result<Vec<RoutineChange>, ContractError> {
    reading
        .routines
        .iter()
        .map(|item| routine_change(item, routines))
        .collect()
}

pub fn draft(reading: &Reading, tasks: &[Task]) -> Vec<Value> {
    let title_of = |number| pick(number, tasks).map(|task| task.title.as_str());
    reading
        .items
        .iter()
        .map(|item| {
            json!({
                "action": item.action,
                "tugas": title_of(item.task_id),
                "induk": title_of(item.parent_id),
                "title": item.title,
                "jenis": item.timing,
                "starts_on": item.starts_on,
                "due_at": item.due_at,
                "duration_min": item.duration_min,
                "priority": item.priority,
                "fixed_start": item.fixed_start,
            })
        })
        .collect()
}

fn sort_new(item: &Item, zone: Tz) -> (Option<NaiveDate>, Option<DateTime<Utc>>) {
    let day = item.starts_on;
    match item.timing {
        Some(Timing::Fixed) => {
            let date = item.fixed_start.or(item.due_at).map(|at| day_in(at, zone));
            (day.or(date), None)
        }
        Some(Timing::Deadline) if item.due_at.is_none() => {
            (None, day.map(|day| day_end(day, zone)))
        }
        _ => (day, item.due_at),
    }
}

fn retime(item: &Item, task: &Task, zone: Tz) -> TaskPatch {
    let given = TaskPatch {
        starts_on: item.starts_on.map(Some),
        due_at: item.due_at.map(Some),
        fixed_start: item.fixed_start.map(Some),
        ..TaskPatch::default()
    };
    if task.routine_id.is_some() || item.timing == task.timing() {
        return given;
    }
    match item.timing {
        Some(Timing::Fixed) => {
            let date = item
                .fixed_start
                .or(item.due_at)
                .or(task.due_at)
                .map(|at| day_in(at, zone));
            let day = item.starts_on.or(date);
            let kept = task
                .fixed_start
                .filter(|start| Some(day_in(*start, zone)) == day);
            TaskPatch {
                starts_on: Some(day),
                due_at: Some(None),
                fixed_start: Some(item.fixed_start.or(kept)),
                ..given
            }
        }
        Some(Timing::Deadline) => {
            let planned = task
                .starts_on
                .or(task.fixed_start.map(|start| day_in(start, zone)));
            if item
                .due_at
                .is_some_and(|due| Some(day_in(due, zone)) != planned)
            {
                return given;
            }
            let day = item.starts_on.or(task.starts_on);
            let due_at = item
                .due_at
                .or(day.map(|day| day_end(day, zone)))
                .or(task.fixed_start);
            TaskPatch {
                starts_on: Some(None),
                due_at: Some(due_at),
                fixed_start: Some(item.fixed_start),
                ..given
            }
        }
        None => given,
    }
}

fn change(item: &Item, tasks: &[Task], zone: Tz) -> Result<Change, ContractError> {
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
        Action::New | Action::Subtask => {
            let (starts_on, due_at) = sort_new(item, zone);
            Change::Create(NewTask {
                parent_id: match item.action {
                    Action::Subtask => Some(resolve(item.parent_id, tasks)?),
                    _ => None,
                },
                title: title.ok_or(ContractError::Title)?,
                starts_on,
                due_at,
                fixed_start: item.fixed_start,
                duration_min: item.duration_min,
                priority: item.priority,
            })
        }
        Action::Update => {
            let task = pick(item.task_id, tasks).ok_or(ContractError::UnknownTask)?;
            Change::Update(
                task.id,
                TaskPatch {
                    title,
                    duration_min: item.duration_min,
                    priority: item.priority,
                    ..retime(item, task, zone)
                },
            )
        }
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

fn routine_change(
    item: &RoutineItem,
    routines: &[Routine],
) -> Result<RoutineChange, ContractError> {
    let title = item.title.clone().filter(|title| !title.trim().is_empty());
    let known = || pick(item.routine_id, routines).ok_or(ContractError::UnknownTask);
    let (id, input) = match item.action {
        RoutineAction::Stop => return Ok(RoutineChange::Stop(known()?.id)),
        RoutineAction::New => (
            None,
            RoutineInput {
                title: title.ok_or(ContractError::Title)?,
                weekdays: item.weekdays.clone().unwrap_or_default(),
                month_day: item.month_day,
                start_time: item
                    .start_time
                    .or(item.month_day.map(|_| MONTHLY_START))
                    .ok_or(ContractError::Routine)?,
                duration_min: item.duration_min.unwrap_or(DEFAULT_MINUTES),
                priority: item.priority.unwrap_or(DEFAULT_PRIORITY),
            },
        ),
        RoutineAction::Update => {
            let routine = known()?;
            let patch = RoutinePatch {
                title,
                weekdays: item.weekdays.clone(),
                month_day: item.month_day,
                start_time: item.start_time,
                duration_min: item.duration_min,
                priority: item.priority,
            };
            (Some(routine.id), patch.onto(routine))
        }
    };
    input
        .checked()
        .map(|input| RoutineChange::Save(id, input))
        .map_err(|_| ContractError::Routine)
}

fn pick<T>(number: Option<usize>, list: &[T]) -> Option<&T> {
    list.get(number?.checked_sub(1)?)
}

fn resolve(number: Option<usize>, tasks: &[Task]) -> Result<Uuid, ContractError> {
    pick(number, tasks)
        .map(|task| task.id)
        .ok_or(ContractError::UnknownTask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::time::DEFAULT_ZONE;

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
            routine_id: None,
            starts_on: None,
        }
    }

    fn single(item: &str) -> Result<Vec<Change>, ContractError> {
        let reading = parse(&format!(r#"{{"items":[{item}],"question":null}}"#))?;
        changes(&reading, &[task(10), task(20)], DEFAULT_ZONE)
    }

    fn retimed(before: Task, item: &str) -> (Option<String>, Option<String>, Option<String>) {
        let reading = parse(&format!(r#"{{"items":[{item}]}}"#)).unwrap();
        let result = changes(&reading, std::slice::from_ref(&before), DEFAULT_ZONE).unwrap();
        let [Change::Update(_, patch)] = result.as_slice() else {
            panic!("harus update");
        };
        let show = |at: DateTime<Utc>| {
            at.with_timezone(&DEFAULT_ZONE)
                .format("%dT%H:%M")
                .to_string()
        };
        (
            patch
                .starts_on
                .unwrap_or(before.starts_on)
                .map(|day| day.format("%d").to_string()),
            patch.due_at.unwrap_or(before.due_at).map(show),
            patch.fixed_start.unwrap_or(before.fixed_start).map(show),
        )
    }

    fn some(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    #[test]
    fn jenis_menentukan_kolom_tanggal_tugas_baru() {
        let created = |item: &str| {
            let result = single(item).unwrap();
            let [Change::Create(created)] = result.as_slice() else {
                panic!("harus satu tugas baru");
            };
            (created.starts_on, created.due_at.is_some())
        };
        let day = "2027-01-17".parse().ok();
        assert_eq!(
            created(
                r#"{"action":"new","title":"Upload","jenis":"tetap","due_at":"2027-01-17T23:59:00+07:00"}"#
            ),
            (day, false)
        );
        assert_eq!(
            created(
                r#"{"action":"new","title":"Upload","jenis":"deadline","starts_on":"2027-01-17"}"#
            ),
            (None, true)
        );
        assert_eq!(
            created(
                r#"{"action":"new","title":"Upload","jenis":"deadline","starts_on":"2027-01-17","due_at":"2027-01-20T23:59:00+07:00"}"#
            ),
            (day, true)
        );
    }

    #[test]
    fn ralat_jenis_memindahkan_tanggalnya() {
        let deadline = || Task {
            due_at: "2027-01-17T23:59:00+07:00".parse().ok(),
            fixed_start: "2027-01-12T15:00:00+07:00".parse().ok(),
            ..task(1)
        };
        let fixed = || Task {
            starts_on: "2027-01-17".parse().ok(),
            fixed_start: "2027-01-17T15:00:00+07:00".parse().ok(),
            ..task(1)
        };
        let update = |rest: &str| format!(r#"{{"action":"update","task_id":1{rest}}}"#);
        assert_eq!(
            retimed(deadline(), &update(r#","jenis":"tetap""#)),
            (some("17"), None, None)
        );
        assert_eq!(
            retimed(fixed(), &update(r#","jenis":"deadline""#)),
            (None, some("17T23:59"), None)
        );
        assert_eq!(
            retimed(
                fixed(),
                &update(r#","jenis":"deadline","due_at":"2027-01-20T23:59:00+07:00""#)
            ),
            (some("17"), some("20T23:59"), some("17T15:00"))
        );
        assert_eq!(
            retimed(deadline(), &update(r#","duration_min":90"#)),
            (None, some("17T23:59"), some("12T15:00"))
        );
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
    fn tanggal_mulai_dibedakan_dari_deadline() {
        let result =
            single(r#"{"action":"new","title":"Meet Bluebyte","starts_on":"2027-01-09"}"#).unwrap();
        let [Change::Create(created)] = result.as_slice() else {
            panic!("harus satu tugas baru");
        };
        assert_eq!(created.starts_on, "2027-01-09".parse().ok());
        assert_eq!(created.due_at, None);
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

    fn habit(item: &str) -> Result<Vec<RoutineChange>, ContractError> {
        let reading = parse(&format!(r#"{{"items":[],"routines":[{item}]}}"#))?;
        let known = Routine {
            id: Uuid::from_u128(7),
            title: "Olahraga".to_owned(),
            weekdays: vec![1, 3],
            month_day: None,
            start_time: "06:00".parse().unwrap(),
            duration_min: 30,
            priority: 2,
        };
        routine_changes(&reading, &[known])
    }

    #[test]
    fn rutinitas_diubah_tanpa_menghilangkan_yang_tidak_disebut() {
        let result = habit(r#"{"action":"update","routine_id":1,"start_time":"07:00"}"#).unwrap();
        let [RoutineChange::Save(Some(id), input)] = result.as_slice() else {
            panic!("harus mengubah rutinitas");
        };
        assert_eq!(*id, Uuid::from_u128(7));
        assert_eq!(input.weekdays, [1, 3]);
        assert_eq!(input.duration_min, 30);
        assert_eq!(input.start_time, "07:00".parse().unwrap());
    }

    #[test]
    fn rutinitas_bulanan_tanpa_jam_mulai_pukul_sembilan() {
        for item in [
            r#"{"action":"new","title":"Bayar Claude","month_day":25}"#,
            r#"{"action":"new","title":"Bayar Claude","month_day":25,"weekdays":[],"start_time":null}"#,
        ] {
            let result = habit(item).unwrap();
            let [RoutineChange::Save(None, input)] = result.as_slice() else {
                panic!("harus rutinitas baru");
            };
            assert_eq!(input.month_day, Some(25));
            assert_eq!(input.start_time, MONTHLY_START);
        }
    }

    #[test]
    fn rutinitas_tanpa_jam_atau_hari_ditolak() {
        for item in [
            r#"{"action":"new","title":"A","weekdays":[1]}"#,
            r#"{"action":"new","title":"A","start_time":"06:00"}"#,
            r#"{"action":"new","title":"A","weekdays":[9],"start_time":"06:00"}"#,
            r#"{"action":"new","title":"A","month_day":32}"#,
        ] {
            assert_eq!(habit(item), Err(ContractError::Routine));
        }
        assert_eq!(
            habit(r#"{"action":"stop","routine_id":2}"#),
            Err(ContractError::UnknownTask)
        );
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
