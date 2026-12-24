use chrono::{DateTime, Duration, Utc};

use super::{
    model::{Block, MsgMode, Task, TaskStatus},
    planner::{Arrangement, Results},
    routine::Routine,
    scheduler::{Placement, Problem, Span},
    time::{clock, date, moment, range, weekday_name, wib},
};

pub const EMPTY_SCHEDULE: &str = "Belum ada jadwal.";
pub const NOT_UNDERSTOOD: &str = "Aku belum nangkep tugasnya. Coba tulis lagi, ya.";
pub const NOT_HEARD: &str = "Suaramu belum kedengeran jelas. Rekam lagi, ya.";
pub const NOTHING_ACTIVE: &str = "Nggak ada yang lagi jalan.";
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

#[derive(Debug, Clone, PartialEq)]
pub enum RoutineNote {
    Created(Routine),
    Updated(Routine),
    Stopped(String),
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
        [task] => sentences.push(noted(task, "udah kucatat", results, now)),
        tasks => sentences.extend(many(tasks, results, now)),
    }
    for (outcome, task) in changed {
        let title = &task.title;
        match outcome {
            Outcome::Created => {}
            Outcome::Updated => sentences.push(noted(task, "udah kuubah", results, now)),
            Outcome::Duplicate => sentences.push(format!("{title} udah ada di daftar.")),
            Outcome::Done => sentences.push(format!("{title} beres.")),
            Outcome::Cancelled => sentences.push(format!("{title} kubatalin.")),
        }
    }
    if sentences.is_empty() {
        NOT_UNDERSTOOD.to_owned()
    } else {
        sentences.join(" ")
    }
}

pub fn problem(problem: &Problem, task: &Task, now: DateTime<Utc>) -> String {
    let day = task
        .routine_id
        .and(task.due_at)
        .map(|due| format!(" pada {}", date(due)))
        .unwrap_or_default();
    match (problem, task.due_at) {
        (Problem::Deadline, Some(due)) => {
            format!("nggak muat sebelum deadline {}", moment(due, now))
        }
        (Problem::Deadline | Problem::NoRoom, _) => {
            format!("belum ada waktu kosong yang cukup{day}")
        }
        (Problem::Past, _) => format!("jam mulainya udah lewat{day}"),
        (Problem::Conflict { with, .. }, _) => format!("jamnya bentrok sama {with}{day}"),
    }
}

pub fn arranged(title: &str, arrangement: &Arrangement, now: DateTime<Utc>) -> String {
    let mut text = format!(
        "{title} {}.{}",
        scheduled(&arrangement.placement, now),
        limit_note(&arrangement.placement)
    );
    if let Some(note) = shifted(&arrangement.shifted, now) {
        text.push(' ');
        text.push_str(&note);
    }
    text
}

pub fn shifted(tasks: &[(String, DateTime<Utc>)], now: DateTime<Utc>) -> Option<String> {
    let moved = tasks
        .iter()
        .map(|(title, starts_at)| format!("{title} ke {}", moment(*starts_at, now)))
        .collect();
    (!tasks.is_empty()).then(|| format!("Kugeser: {}.", join(moved)))
}

pub fn routine_saved(
    note: &RoutineNote,
    routine: &Routine,
    first: Option<DateTime<Utc>>,
    blocked: &[String],
    now: DateTime<Utc>,
) -> String {
    let verb = match note {
        RoutineNote::Updated(_) => "udah kuubah",
        _ => "jadi rutinitas",
    };
    let ends = routine.start_time + Duration::minutes(i64::from(routine.duration_min));
    let mut text = format!(
        "{} {verb}: {} {} sampai {}",
        routine.title,
        repeats(routine),
        routine.start_time.format("%H.%M"),
        ends.format("%H.%M")
    );
    if let Some(first) = first {
        text.push_str(&format!(", berikutnya {}", moment(first, now)));
    }
    text.push('.');
    if let [cause, others @ ..] = blocked {
        text.push_str(&format!(" Belum dapat jadwal: {cause}"));
        if !others.is_empty() {
            text.push_str(&format!(", dan {} hari lain", others.len()));
        }
        text.push('.');
    }
    text
}

pub fn routine_stopped(title: &str) -> String {
    format!("Rutinitas {title} udah kustop.")
}

pub fn block_done(title: &str, next: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
    match next {
        Some(next) => format!("Sesi {title} beres, lanjut {}.", moment(next, now)),
        None => format!("{title} beres."),
    }
}

pub fn postponed(title: &str, starts_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    format!("{title} kumundurin ke {}.", moment(starts_at, now))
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

fn repeats(routine: &Routine) -> String {
    if let Some(day) = routine.month_day {
        return format!("tiap tanggal {day} jam");
    }
    if routine.weekdays.len() == 7 {
        return "tiap hari".to_owned();
    }
    let names = routine
        .weekdays
        .iter()
        .map(|weekday| weekday_name(*weekday).to_owned())
        .collect();
    format!("tiap {}", join(names))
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
    for (titles, verb) in [(placed, "kujadwalin"), (noted_only, "kucatat")] {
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
            format!("kujadwalin {}", range(*starts_at, *ends_at, now))
        }
        [first, ..] => format!(
            "kubagi jadi {} sesi, mulai {}",
            placement.spans.len(),
            moment(first.starts_at, now)
        ),
        [] => "udah kucatat".to_owned(),
    }
}

fn limit_note(placement: &Placement) -> &'static str {
    if placement.over_limit {
        " Hari itu jadi lewat batas harian."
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
            routine_id: None,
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
            "Laporan udah kucatat, deadline besok 23.59."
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
            "3 tugas kucatat: A, B, dan C. D beres."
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
            "Laporan kujadwalin besok 15.00 sampai 17.00, deadline Jumat, 25 Des 23.59."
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
            "Skripsi kubagi jadi 2 sesi, mulai besok 09.00. Hari itu jadi lewat batas harian."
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
            "Laporan udah kucatat, tapi nggak muat sebelum deadline hari ini 17.00."
        );
    }
}
