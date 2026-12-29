use chrono::{DateTime, Duration, Utc};
use schenary_api::{
    db,
    domain::{
        model::{Block, MsgMode, NewTask, Task, TaskPatch, TaskStatus},
        planner::Choice,
        scheduler::{BusyWindow, WorkWindow},
        settings::{Quiet, Settings, Voice},
        time::{DEFAULT_ZONE, Local},
    },
    error::AppError,
    services::{
        answer::Answer,
        messages::handle,
        plan::{self, BlockAction},
        settings,
    },
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{database::begin, support::FakeAi};

pub fn at(value: &str) -> DateTime<Utc> {
    format!("2026-12-{value}:00+07:00").parse().unwrap()
}

pub fn wib(at: DateTime<Utc>) -> Local {
    at.with_timezone(&DEFAULT_ZONE)
}

pub fn here(value: &str) -> Local {
    wib(at(value))
}

pub fn hours(max_daily_min: i32) -> Settings {
    Settings {
        max_daily_min,
        work_hours: (1..=5)
            .map(|weekday| WorkWindow {
                weekday,
                start_time: "09:00".parse().unwrap(),
                end_time: "17:00".parse().unwrap(),
            })
            .collect(),
        busy_times: Vec::new(),
        quiet: Quiet::default(),
        voice: Voice::default(),
    }
}

pub async fn add(
    conn: &mut PgConnection,
    owner: Uuid,
    title: &str,
    minutes: i32,
    due_at: Option<&str>,
) -> Task {
    let task = NewTask {
        title: title.to_owned(),
        duration_min: Some(minutes),
        due_at: due_at.map(at),
        ..NewTask::default()
    };
    db::tasks::insert(conn, owner, &task).await.unwrap()
}

pub async fn say(conn: &mut PgConnection, owner: Uuid, reply: &str, now: Local) -> Answer {
    let (_, ai) = FakeAi::start(&[reply]).await;
    handle(conn, &ai, owner, "kalimat bebas", MsgMode::Text, now)
        .await
        .unwrap()
}

pub async fn blocks(conn: &mut PgConnection, owner: Uuid) -> Vec<Block> {
    db::plan::open(conn, owner).await.unwrap()
}

async fn starts(conn: &mut PgConnection, owner: Uuid) -> Vec<(String, DateTime<Utc>)> {
    blocks(conn, owner)
        .await
        .into_iter()
        .map(|block| (block.title, block.starts_at))
        .collect()
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn tidak_menjadwalkan_sebelum_pengaturan_awal_selesai() {
    let (mut tx, owner) = begin().await;
    let now = here("22T08:00");
    let created = r#"{"items":[{"action":"new","title":"Laporan","duration_min":60}]}"#;
    let answer = say(&mut tx, owner, created, now).await;
    assert_eq!(answer.reply, "Laporan udah kucatat.");
    assert!(blocks(&mut tx, owner).await.is_empty());

    settings::save(&mut tx, owner, &hours(300), now)
        .await
        .unwrap();
    assert_eq!(
        starts(&mut tx, owner).await,
        [("Laporan".to_owned(), at("23T09:00"))]
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn kalimat_besok_sore_terjadwal_dan_deadline_baru_tidak_dobel() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &hours(300), now)
        .await
        .unwrap();
    let first = say(
        &mut tx,
        owner,
        r#"{"items":[{"action":"new","title":"Laporan","fixed_start":"2026-12-24T15:00:00+07:00","duration_min":120}]}"#,
        now,
    )
    .await;
    assert_eq!(first.reply, "Laporan kujadwalin besok 15.00 sampai 17.00.");
    assert_eq!(first.tasks[0].scheduled_at, Some(at("24T15:00")));

    let second = say(
        &mut tx,
        owner,
        r#"{"items":[{"action":"update","task_id":1,"due_at":"2026-12-25T23:59:00+07:00"}]}"#,
        now,
    )
    .await;
    assert!(second.reply.starts_with("Laporan udah kuubah"));
    assert_eq!(
        starts(&mut tx, owner).await,
        [("Laporan".to_owned(), at("24T15:00"))]
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn batas_harian_penuh_masuk_hari_kerja_berikutnya() {
    let (mut tx, owner) = begin().await;
    let now = here("24T08:00");
    settings::save(&mut tx, owner, &hours(120), now)
        .await
        .unwrap();
    for title in ["A", "B"] {
        let item =
            format!(r#"{{"items":[{{"action":"new","title":"{title}","duration_min":100}}]}}"#);
        say(&mut tx, owner, &item, now).await;
    }
    assert_eq!(
        starts(&mut tx, owner).await,
        [
            ("A".to_owned(), at("25T09:00")),
            ("B".to_owned(), at("28T09:00"))
        ]
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn mendesak_menggeser_yang_longgar_tanpa_bertanya() {
    let (mut tx, owner) = begin().await;
    let before = here("22T08:00");
    settings::save(&mut tx, owner, &hours(120), before)
        .await
        .unwrap();
    let relaxed = r#"{"items":[{"action":"new","title":"Santai","duration_min":120}]}"#;
    say(&mut tx, owner, relaxed, before).await;
    let urgent = r#"{"items":[{"action":"new","title":"Mendesak","duration_min":60,"due_at":"2026-12-23T17:00:00+07:00"}]}"#;
    let answer = say(&mut tx, owner, urgent, here("23T08:00")).await;
    assert_eq!(
        answer.reply,
        "Mendesak kujadwalin hari ini 09.00 sampai 10.00, deadline hari ini 17.00. Kugeser: Santai ke besok 09.00."
    );
    assert!(answer.stuck.is_empty());
    assert_eq!(
        starts(&mut tx, owner).await,
        [
            ("Mendesak".to_owned(), at("23T09:00")),
            ("Santai".to_owned(), at("24T09:00"))
        ]
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn tidak_muat_ditawari_pilihan_lalu_dijalankan() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &hours(120), now)
        .await
        .unwrap();
    add(&mut tx, owner, "Padat", 120, Some("23T17:00")).await;
    let urgent = r#"{"items":[{"action":"new","title":"Mendesak","duration_min":60,"due_at":"2026-12-23T17:00:00+07:00"}]}"#;
    let answer = say(&mut tx, owner, urgent, now).await;
    assert_eq!(
        answer.reply,
        "Mendesak udah kucatat, tapi nggak muat sebelum deadline hari ini 17.00."
    );
    assert!(answer.tasks.is_empty());
    let stuck = &answer.stuck[0];
    assert!(stuck.needs_hours);
    assert_eq!(stuck.choices, [Choice::OverLimit]);

    let arranged = plan::arrange(&mut tx, owner, stuck.task.id, Choice::OverLimit, now)
        .await
        .unwrap();
    assert_eq!(
        arranged.reply,
        "Mendesak kujadwalin hari ini 11.10 sampai 12.10. Hari itu jadi lewat batas harian."
    );
    let again = plan::arrange(&mut tx, owner, stuck.task.id, Choice::OverLimit, now).await;
    assert!(matches!(again, Err(AppError::Stale)));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn selesai_menutup_sesi_lalu_tugas_tanpa_memakai_ai() {
    let (mut tx, owner) = begin().await;
    let now = here("22T08:00");
    add(&mut tx, owner, "Skripsi", 200, None).await;
    settings::save(&mut tx, owner, &hours(120), now)
        .await
        .unwrap();
    assert_eq!(blocks(&mut tx, owner).await.len(), 2);

    let (fake, ai) = FakeAi::start(&[]).await;
    let idle = handle(&mut tx, &ai, owner, "selesai", MsgMode::Text, now)
        .await
        .unwrap();
    assert_eq!(idle.reply, "Nggak ada yang lagi jalan.");
    let first = handle(
        &mut tx,
        &ai,
        owner,
        "selesai",
        MsgMode::Text,
        here("23T09:30"),
    )
    .await
    .unwrap();
    assert_eq!(first.reply, "Sesi Skripsi beres, lanjut besok 09.00.");
    let last = handle(
        &mut tx,
        &ai,
        owner,
        "udah beres",
        MsgMode::Text,
        here("24T09:30"),
    )
    .await
    .unwrap();
    assert_eq!(last.reply, "Skripsi beres.");
    assert_eq!(fake.calls(), 0);
    let active = db::tasks::list(&mut tx, owner, TaskStatus::Active)
        .await
        .unwrap();
    assert!(active.is_empty());
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn kerjakan_hanya_satu_dan_tunda_paling_banyak_dua_kali() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    add(&mut tx, owner, "A", 60, Some("23T17:00")).await;
    add(&mut tx, owner, "B", 60, Some("23T23:59")).await;
    settings::save(&mut tx, owner, &hours(300), now)
        .await
        .unwrap();
    let open = blocks(&mut tx, owner).await;
    let (a, b) = (open[0].id, open[1].id);

    plan::act(&mut tx, owner, a, BlockAction::Start, now)
        .await
        .unwrap();
    let second = plan::act(&mut tx, owner, b, BlockAction::Start, now).await;
    assert!(matches!(second, Err(AppError::Invalid(_))));

    let later = here("23T09:05");
    let moved = plan::act(&mut tx, owner, a, BlockAction::Snooze, later)
        .await
        .unwrap();
    assert_eq!(moved.reply, "A kumundurin ke hari ini 11.20.");
    plan::act(&mut tx, owner, a, BlockAction::Snooze, later)
        .await
        .unwrap();
    let third = plan::act(&mut tx, owner, a, BlockAction::Snooze, later).await;
    assert!(matches!(third, Err(AppError::Invalid(_))));
    let stranger = plan::act(&mut tx, Uuid::nil(), a, BlockAction::Done, later).await;
    assert!(matches!(stranger, Err(AppError::Stale)));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn mengubah_menandai_dan_menghapus_tugas_mengikuti_jadwal() {
    let (mut tx, owner) = begin().await;
    let now = here("22T08:00");
    let task = add(&mut tx, owner, "Esai", 60, None).await;
    let other = add(&mut tx, owner, "Baca", 60, None).await;
    settings::save(&mut tx, owner, &hours(300), now)
        .await
        .unwrap();

    let longer = TaskPatch {
        duration_min: Some(90),
        ..TaskPatch::default()
    };
    let answer = plan::update(&mut tx, owner, task.id, &longer, now)
        .await
        .unwrap();
    assert_eq!(answer.tasks[0].scheduled_at, Some(at("23T11:20")));

    let renamed = TaskPatch {
        title: Some("Esai final".to_owned()),
        ..TaskPatch::default()
    };
    plan::update(&mut tx, owner, task.id, &renamed, now)
        .await
        .unwrap();
    assert_eq!(
        starts(&mut tx, owner).await[1],
        ("Esai final".to_owned(), at("23T11:20"))
    );

    let done = TaskPatch::status(TaskStatus::Done);
    plan::update(&mut tx, owner, task.id, &done, now)
        .await
        .unwrap();
    assert_eq!(blocks(&mut tx, owner).await.len(), 1);
    let active = TaskPatch::status(TaskStatus::Active);
    let back = plan::update(&mut tx, owner, task.id, &active, now)
        .await
        .unwrap();
    assert!(back.tasks[0].scheduled_at.is_some());

    plan::remove(&mut tx, owner, other.id, now).await.unwrap();
    assert_eq!(blocks(&mut tx, owner).await.len(), 1);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn jam_sibuk_baru_memindahkan_jadwal_tapi_bukan_jam_pilihan_sendiri() {
    let (mut tx, owner) = begin().await;
    let now = here("22T08:00");
    add(&mut tx, owner, "Bebas", 60, None).await;
    let chosen = NewTask {
        title: "Rapat".to_owned(),
        fixed_start: Some(at("28T14:00")),
        ..NewTask::default()
    };
    db::tasks::insert(&mut tx, owner, &chosen).await.unwrap();
    settings::save(&mut tx, owner, &hours(300), now)
        .await
        .unwrap();

    let mut changed = hours(300);
    changed.busy_times.push(BusyWindow {
        label: "Kuliah".to_owned(),
        weekday: 3,
        start_time: "09:00".parse().unwrap(),
        end_time: "12:00".parse().unwrap(),
    });
    settings::save(&mut tx, owner, &changed, now).await.unwrap();
    assert_eq!(
        starts(&mut tx, owner).await,
        [
            ("Bebas".to_owned(), at("23T12:00")),
            ("Rapat".to_owned(), at("28T14:00"))
        ]
    );
    let (onboarded, stored) = db::settings::load(&mut tx, owner).await.unwrap();
    assert!(onboarded);
    assert_eq!(stored, changed);

    let (fake, ai) = FakeAi::start(&[]).await;
    let today = here("23T08:00");
    let agenda = handle(
        &mut tx,
        &ai,
        owner,
        "hari ini ada apa",
        MsgMode::Text,
        today,
    )
    .await
    .unwrap();
    assert_eq!(agenda.reply, "Hari ini: 12.00 Bebas.");
    let tomorrow = handle(&mut tx, &ai, owner, "besok ada apa", MsgMode::Text, today)
        .await
        .unwrap();
    assert_eq!(tomorrow.reply, "Belum ada jadwal.");
    assert_eq!(fake.calls(), 0);

    let week = db::plan::between(
        &mut tx,
        owner,
        at("23T00:00"),
        at("23T00:00") + Duration::days(7),
    )
    .await
    .unwrap();
    assert_eq!(week.len(), 2);
    tx.rollback().await.unwrap();
}

fn nights() -> Settings {
    Settings {
        work_hours: (1..=7)
            .map(|weekday| WorkWindow {
                weekday,
                start_time: "13:00".parse().unwrap(),
                end_time: "01:00".parse().unwrap(),
            })
            .collect(),
        ..hours(300)
    }
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn kegiatan_bertanggal_ditaruh_di_harinya_bukan_h_min_tiga() {
    let (mut tx, owner) = begin().await;
    let now = here("21T14:00");
    settings::save(&mut tx, owner, &nights(), now)
        .await
        .unwrap();
    let event = r#"{"items":[{"action":"new","title":"Meet","starts_on":"2026-12-29"}]}"#;
    let answer = say(&mut tx, owner, event, now).await;
    assert_eq!(
        answer.reply,
        "Meet kujadwalin Selasa, 29 Des 13.00 sampai 14.00."
    );
    let dated =
        r#"{"items":[{"action":"new","title":"Laporan","due_at":"2026-12-29T23:59:00+07:00"}]}"#;
    let dated = say(&mut tx, owner, dated, now).await;
    assert_eq!(dated.tasks[0].scheduled_at, Some(at("22T13:00")));

    let moved = TaskPatch {
        starts_on: Some("2026-12-27".parse().ok()),
        ..TaskPatch::default()
    };
    plan::update(&mut tx, owner, dated.tasks[0].id, &moved, now)
        .await
        .unwrap();
    assert_eq!(
        starts(&mut tx, owner).await,
        [
            ("Laporan".to_owned(), at("27T13:00")),
            ("Meet".to_owned(), at("29T13:00"))
        ]
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn jam_aktif_lewat_tengah_malam_dipakai_dan_di_luarnya_dilepas() {
    let (mut tx, owner) = begin().await;
    let now = here("24T00:05");
    let early = NewTask {
        title: "Meet".to_owned(),
        fixed_start: Some(at("29T06:00")),
        ..NewTask::default()
    };
    let early = db::tasks::insert(&mut tx, owner, &early).await.unwrap();
    let saved = settings::save(&mut tx, owner, &nights(), now)
        .await
        .unwrap();
    assert_eq!(
        saved.stuck[0].message,
        "Jamnya di luar jam aktifmu (13.00 sampai 01.00)"
    );
    assert_eq!(saved.stuck[0].choices, [Choice::AnyTime]);

    let late = TaskPatch {
        fixed_start: Some(Some(at("30T00:30"))),
        duration_min: Some(30),
        ..TaskPatch::default()
    };
    plan::update(&mut tx, owner, early.id, &late, now)
        .await
        .unwrap();
    assert_eq!(starts(&mut tx, owner).await[0].1, at("30T00:30"));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn mengisi_jam_di_luar_jam_aktif_ditolak() {
    let (mut tx, owner) = begin().await;
    let now = here("23T14:00");
    settings::save(&mut tx, owner, &nights(), now)
        .await
        .unwrap();
    let task = add(&mut tx, owner, "Meet", 60, None).await;
    let outside = TaskPatch {
        fixed_start: Some(Some(at("29T06:00"))),
        ..TaskPatch::default()
    };
    let refused = plan::update(&mut tx, owner, task.id, &outside, now).await;
    assert!(matches!(refused, Err(AppError::Invalid(_))));
    tx.rollback().await.unwrap();
}
