use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::client::ChatMessage;
use crate::domain::{
    model::Task,
    routine::Routine,
    time::{calendar, day_name, wib},
};

const SYSTEM: &str = include_str!("system.txt");

#[derive(Debug, Clone, Deserialize)]
pub struct PastMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub question: String,
    pub draft: Value,
}

pub fn build(
    text: &str,
    now: DateTime<Utc>,
    tasks: &[Task],
    routines: &[Routine],
    history: &[PastMessage],
    pending: Option<&Pending>,
    may_ask: bool,
) -> Vec<ChatMessage> {
    let local = wib(now);
    let active: Vec<Value> = tasks
        .iter()
        .enumerate()
        .map(|(index, task)| {
            json!({
                "id": index + 1,
                "title": task.title,
                "due_at": task.due_at.map(|due| wib(due).format("%Y-%m-%dT%H:%M").to_string()),
                "duration_min": task.duration_min,
                "jadwal": task.scheduled_at.map(|start| wib(start).format("%Y-%m-%dT%H:%M").to_string()),
                "rutin": task.routine_id.is_some(),
            })
        })
        .collect();
    let habits: Vec<Value> = routines
        .iter()
        .enumerate()
        .map(|(index, routine)| {
            json!({
                "id": index + 1,
                "title": routine.title,
                "weekdays": routine.weekdays,
                "month_day": routine.month_day,
                "start_time": routine.start_time.format("%H:%M").to_string(),
                "duration_min": routine.duration_min,
            })
        })
        .collect();
    let past: Vec<String> = history
        .iter()
        .map(|message| format!("{}: {}", message.role, message.content))
        .collect();
    let payload = json!({
        "sekarang": format!("{} {}", day_name(&local), local.format("%Y-%m-%dT%H:%M:%S%:z")),
        "kalender": calendar(now),
        "tugas_aktif": active,
        "rutinitas": habits,
        "riwayat": past,
        "pertanyaan_tertunda": pending.map(|pending| json!({
            "pertanyaan": pending.question,
            "draf": pending.draft,
        })),
        "boleh_bertanya": may_ask,
        "pesan": text,
    });
    vec![
        ChatMessage {
            role: "system",
            content: SYSTEM.to_owned(),
        },
        ChatMessage {
            role: "user",
            content: payload.to_string(),
        },
    ]
}
