use chrono::{DateTime, Utc};

use super::{
    model::{Block, MsgMode, Task, TaskStatus},
    planner::{Arrangement, Results},
    scheduler::{Placement, Problem, Span},
    time::{clock, moment, range, wib},
};

pub const EMPTY_SCHEDULE: &str = "Belum ada jadwal.";
pub const NOT_UNDERSTOOD: &str = "Aku belum menangkap tugasnya. Coba tulis lagi.";
pub const NOT_HEARD: &str = "Suaramu belum terbaca. Rekam lagi, ya.";
pub const NOTHING_ACTIVE: &str = "Tidak ada yang sedang berjalan.";
pub const MISSED_WITHOUT_ROOM: &str = "Terlewat dan belum dapat jadwal baru.";
pub const ROOM_AGAIN: &str = "Sekarang sudah ada waktu kosong";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Created,
    Updated,
    Duplicate,
    Done,
    Cancelled,
}

impl Outcome {
    pub fn of(status: Option<TaskStatus>) -> Self {
        match status {
            Some(TaskStatus::Done) => Self::Done,
            Some(TaskStatus::Cancelled) => Self::Cancelled,
            Some(TaskStatus::Active) | None => Self::Updated,
        }
    }
}

pub fn mode_changed(mode: MsgMode) -> &'static str {
    match mode {
        MsgMode::Voice => "Oke, mulai sekarang kujawab pakai suara.",
        MsgMode::Text => "Oke, mulai sekarang kujawab pakai teks.",
    }
}

pub fn compose(changed: &[(Outcome, Task)], results: &Results, now: DateTime<Utc>) -> String {
    let created: Vec<&Task> = changed
        .iter()
        .filter(|(outcome, _)| *outcome == Outcome::Created)
        .map(|(_, task)| task)
        .collect();
    let mut sentences = Vec::new();
    match created.as_slice() {
        [] => {}
        [task] => sentences.push(noted(task, "dicatat", results, now)),
        tasks => sentences.extend(many(tasks, results, now)),
    }
    for (outcome, task) in changed {
        let title = &task.title;
        match outcome {
            Outcome::Created => {}
            Outcome::Updated => sentences.push(noted(task, "diperbarui", results, now)),
            Outcome::Duplicate => sentences.push(format!("{title} sudah ada di daftar.")),
            Outcome::Done => sentences.push(format!("{title} selesai.")),
            Outcome::Cancelled => sentences.push(format!("{title} dibatalkan.")),
        }
    }
    if sentences.is_empty() {
        NOT_UNDERSTOOD.to_owned()
    } else {
        sentences.join(" ")
    }
}

pub fn problem(problem: &Problem, task: &Task, now: DateTime<Utc>) -> String {
    match (problem, task.due_at) {
        (Problem::Deadline, Some(due)) => {
            format!("tidak muat sebelum deadline {}", moment(due, now))
        }
        (Problem::Deadline | Problem::NoRoom, _) => "belum ada waktu kosong yang cukup".to_owned(),
        (Problem::Past, _) => "jam mulainya sudah lewat".to_owned(),
        (Problem::Conflict { with, .. }, _) => format!("jamnya bentrok dengan {with}"),
    }
}

pub fn arranged(title: &str, arrangement: &Arrangement, now: DateTime<Utc>) -> String {
    let mut text = format!(
        "{title} {}.{}",
        scheduled(&arrangement.placement, now),
        limit_note(&arrangement.placement)
    );
    if !arrangement.shifted.is_empty() {
        let shifted = arrangement
            .shifted
            .iter()
            .map(|(title, span)| format!("{title} ke {}", moment(span.starts_at, now)))
            .collect();
        text.push_str(&format!(" Digeser: {}.", join(shifted)));
    }
    text
}

pub fn block_done(title: &str, next: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
    match next {
        Some(next) => format!("Sesi {title} selesai, lanjut {}.", moment(next, now)),
        None => format!("{title} selesai."),
    }
}

pub fn postponed(title: &str, starts_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    format!("{title} ditunda ke {}.", moment(starts_at, now))
}

pub fn reminder(starts_at: DateTime<Utc>, ends_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let seconds = (starts_at - now).num_seconds();
    if seconds > 60 {
        let minutes = (seconds + 59) / 60;
        format!("Mulai {minutes} menit lagi, {}.", clock(starts_at))
    } else if seconds > -240 {
        format!("Waktunya mulai, sampai {}.", clock(ends_at))
    } else {
        format!("Belum dimulai. Jadwalnya {}.", clock(starts_at))
    }
}

pub fn settings_saved(stuck: usize) -> String {
    match stuck {
        0 => "Pengaturan disimpan.".to_owned(),
        count => format!("Pengaturan disimpan. {count} tugas belum dapat jadwal."),
    }
}

pub fn agenda(blocks: &[&Block], now: DateTime<Utc>) -> String {
    let Some(first) = blocks.first() else {
        return EMPTY_SCHEDULE.to_owned();
    };
    let day = if wib(first.starts_at).date_naive() == wib(now).date_naive() {
        "Hari ini"
    } else {
        "Besok"
    };
    let items = blocks
        .iter()
        .map(|block| format!("{} {}", clock(block.starts_at), block.title))
        .collect();
    format!("{day}: {}.", join(items))
}

pub fn capitalize(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn noted(task: &Task, verb: &str, results: &Results, now: DateTime<Utc>) -> String {
    let title = &task.title;
    match results.get(&task.id) {
        None => format!("{title} {verb}{}.", timing(task, now)),
        Some(Ok(placement)) => format!(
            "{title} {}{}.{}",
            scheduled(placement, now),
            deadline(task, now),
            limit_note(placement)
        ),
        Some(Err(cause)) => format!("{title} {verb}, tapi {}.", problem(cause, task, now)),
    }
}

fn many(tasks: &[&Task], results: &Results, now: DateTime<Utc>) -> Vec<String> {
    let mut placed = Vec::new();
    let mut noted_only = Vec::new();
    let mut failed = Vec::new();
    for task in tasks {
        match results.get(&task.id) {
            Some(Ok(placement)) => placed.extend(
                placement
                    .spans
                    .first()
                    .map(|first| format!("{} {}", task.title, moment(first.starts_at, now))),
            ),
            Some(Err(_)) => failed.push(task.title.clone()),
            None => noted_only.push(task.title.clone()),
        }
    }
    let mut sentences = Vec::new();
    for (titles, verb) in [(placed, "dijadwalkan"), (noted_only, "dicatat")] {
        if !titles.is_empty() {
            sentences.push(format!("{} tugas {verb}: {}.", titles.len(), join(titles)));
        }
    }
    if !failed.is_empty() {
        sentences.push(format!("Belum dapat jadwal: {}.", join(failed)));
    }
    sentences
}

fn scheduled(placement: &Placement, now: DateTime<Utc>) -> String {
    match placement.spans.as_slice() {
        [Span { starts_at, ends_at }] => {
            format!("dijadwalkan {}", range(*starts_at, *ends_at, now))
        }
        [first, ..] => format!(
            "dibagi {} sesi, mulai {}",
            placement.spans.len(),
            moment(first.starts_at, now)
        ),
        [] => "dicatat".to_owned(),
    }
}

fn limit_note(placement: &Placement) -> &'static str {
    if placement.over_limit {
        " Hari itu jadi melewati batas harian."
    } else {
        ""
    }
}

fn deadline(task: &Task, now: DateTime<Utc>) -> String {
    task.due_at
        .map(|due| format!(", deadline {}", moment(due, now)))
        .unwrap_or_default()
}

fn timing(task: &Task, now: DateTime<Utc>) -> String {
    match (task.fixed_start, task.due_at) {
        (Some(start), Some(due)) => format!(
            ", mulai {}, deadline {}",
            moment(start, now),
            moment(due, now)
        ),
        (Some(start), None) => format!(", mulai {}", moment(start, now)),
        (None, Some(due)) => format!(", deadline {}", moment(due, now)),
        (None, None) => String::new(),
    }
}

fn join(items: Vec<String>) -> String {
    match items.as_slice() {
        [only] => only.clone(),
        [first, second] => format!("{first} dan {second}"),
        [rest @ .., last] => format!("{}, dan {last}", rest.join(", ")),
        [] => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::domain::model::TaskStatus;

    fn task(title: &str, due: Option<&str>) -> Task {
        Task {
            id: Uuid::nil(),
            parent_id: None,
            title: title.to_owned(),
            due_at: due.map(|value| value.parse().unwrap()),
            fixed_start: None,
            duration_min: 60,
            priority: 2,
            status: TaskStatus::Active,
            miss_count: 0,
            completed_at: None,
            scheduled_at: None,
        }
    }

    fn now() -> DateTime<Utc> {
        "2026-12-23T07:00:00Z".parse().unwrap()
    }

    #[test]
    fn satu_tugas_menyebut_deadline() {
        let results = [(
            Outcome::Created,
            task("Laporan", Some("2026-12-24T16:59:00Z")),
        )];
        assert_eq!(
            compose(&results, &Results::new(), now()),
            "Laporan dicatat, deadline besok 23.59."
        );
    }

    #[test]
    fn banyak_tugas_digabung_satu_kalimat() {
        let results = [
            (Outcome::Created, task("A", None)),
            (Outcome::Created, task("B", None)),
            (Outcome::Created, task("C", None)),
            (Outcome::Done, task("D", None)),
        ];
        assert_eq!(
            compose(&results, &Results::new(), now()),
            "3 tugas dicatat: A, B, dan C. D selesai."
        );
    }

    #[test]
    fn tanpa_hasil_minta_diulang() {
        assert_eq!(compose(&[], &Results::new(), now()), NOT_UNDERSTOOD);
    }

    fn placement(spans: &[(&str, i64)]) -> Placement {
        Placement {
            spans: spans
                .iter()
                .map(|(start, minutes)| Span::new(start.parse().unwrap(), *minutes))
                .collect(),
            over_limit: false,
        }
    }

    #[test]
    fn jadwal_dan_deadline_disebut() {
        let changed = [(
            Outcome::Created,
            task("Laporan", Some("2026-12-25T16:59:00Z")),
        )];
        let placed = placement(&[("2026-12-24T08:00:00Z", 120)]);
        let results = Results::from([(Uuid::nil(), Ok(placed))]);
        assert_eq!(
            compose(&changed, &results, now()),
            "Laporan dijadwalkan besok 15.00 sampai 17.00, deadline Jumat, 25 Des 23.59."
        );
    }

    #[test]
    fn sesi_terpecah_dan_lewat_batas_disebut() {
        let changed = [(Outcome::Updated, task("Skripsi", None))];
        let mut placed = placement(&[("2026-12-24T02:00:00Z", 60), ("2026-12-25T02:00:00Z", 60)]);
        placed.over_limit = true;
        let results = Results::from([(Uuid::nil(), Ok(placed))]);
        assert_eq!(
            compose(&changed, &results, now()),
            "Skripsi dibagi 2 sesi, mulai besok 09.00. Hari itu jadi melewati batas harian."
        );
    }

    #[test]
    fn tidak_muat_disebut_alasannya() {
        let changed = [(
            Outcome::Created,
            task("Laporan", Some("2026-12-23T10:00:00Z")),
        )];
        let results = Results::from([(Uuid::nil(), Err(Problem::Deadline))]);
        assert_eq!(
            compose(&changed, &results, now()),
            "Laporan dicatat, tapi tidak muat sebelum deadline hari ini 17.00."
        );
    }
}
