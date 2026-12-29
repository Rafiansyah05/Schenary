use chrono::{DateTime, Duration, Utc};
use schenary_api::{
    db,
    domain::{
        model::{TaskPatch, TaskStatus, Timing},
        planner::Choice,
        routine::RoutineInput,
        scheduler::{BusyWindow, WorkWindow},
        settings::Settings,
    },
    error::AppError,
    services::{
        answer::stuck,
        plan::{self, BlockAction},
        routines, settings,
    },
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    database::begin,
    plan::{at, blocks, here, hours, say},
    support::FakeAi,
};

const EVERY_DAY: [i16; 7] = [1, 2, 3, 4, 5, 6, 7];

fn sport(weekdays: &[i16], start_time: &str) -> RoutineInput {
    RoutineInput {
        title: "Olahraga".to_owned(),
        weekdays: weekdays.to_vec(),
        month_day: None,
        start_time: start_time.parse().unwrap(),
        duration_min: 30,
        priority: 2,
    }
}

fn daily() -> Settings {
    let work_hours = EVERY_DAY
        .into_iter()
        .map(|weekday| WorkWindow {
            weekday,
            start_time: "05:00".parse().unwrap(),
            end_time: "22:00".parse().unwrap(),
        })
        .collect();
    Settings {
        work_hours,
        ..hours(300)
    }
}

async fn starts(conn: &mut PgConnection, owner: Uuid) -> Vec<DateTime<Utc>> {
    blocks(conn, owner)
        .await
        .iter()
        .map(|block| block.starts_at)
        .collect()
}

async fn first_week(conn: &mut PgConnection, owner: Uuid) -> Vec<DateTime<Utc>> {
    let mut list = starts(conn, owner).await;
    list.retain(|start| *start < at("30T00:00"));
    list
}

async fn only(conn: &mut PgConnection, owner: Uuid) -> Uuid {
    let list = db::routines::list(conn, owner).await.unwrap();
    assert_eq!(list.len(), 1);
    list[0].id
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn kalimat_rutin_dibuat_diubah_lalu_dihentikan() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    let created = say(
        &mut tx,
        owner,
        r#"{"items":[],"routines":[{"action":"new","title":"Olahraga","weekdays":[1,3,5],"start_time":"06:00","duration_min":30}]}"#,
        now,
    )
    .await;
    assert_eq!(
        created.reply,
        "Olahraga jadi rutinitas: tiap Senin, Rabu, dan Jumat 06.00 sampai 06.30, berikutnya Jumat, 25 Des 06.00."
    );
    assert_eq!(created.created_routines.len(), 1);
    assert_eq!(
        first_week(&mut tx, owner).await,
        [at("25T06:00"), at("28T06:00")]
    );

    let updated = say(
        &mut tx,
        owner,
        r#"{"items":[],"routines":[{"action":"update","routine_id":1,"weekdays":[4,6],"start_time":"19:00"}]}"#,
        now,
    )
    .await;
    assert!(
        updated
            .reply
            .starts_with("Olahraga udah kuubah: tiap Kamis dan Sabtu 19.00")
    );
    assert_eq!(
        first_week(&mut tx, owner).await,
        [at("24T19:00"), at("26T19:00")]
    );

    let stopped = say(
        &mut tx,
        owner,
        r#"{"items":[],"routines":[{"action":"stop","routine_id":1}]}"#,
        now,
    )
    .await;
    assert_eq!(stopped.reply, "Rutinitas Olahraga udah kustop.");
    assert!(blocks(&mut tx, owner).await.is_empty());
    assert!(db::routines::list(&mut tx, owner).await.unwrap().is_empty());
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn rutinitas_bulanan_dibuat_lalu_jadi_mingguan() {
    let (mut tx, owner) = begin().await;
    let now = here("26T08:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    let created = say(
        &mut tx,
        owner,
        r#"{"items":[],"routines":[{"action":"new","title":"Bayar Claude","month_day":25}]}"#,
        now,
    )
    .await;
    assert_eq!(
        created.reply,
        "Bayar Claude jadi rutinitas: tiap tanggal 25 jam 09.00 sampai 10.00, berikutnya Senin, 25 Jan 09.00."
    );
    let next: DateTime<Utc> = "2027-01-25T09:00:00+07:00".parse().unwrap();
    assert_eq!(starts(&mut tx, owner).await, [next]);

    let updated = say(
        &mut tx,
        owner,
        r#"{"items":[],"routines":[{"action":"update","routine_id":1,"weekdays":[1]}]}"#,
        now,
    )
    .await;
    assert!(updated.reply.contains("tiap Senin 09.00"));
    assert_eq!(first_week(&mut tx, owner).await, [at("28T09:00")]);
    let saved = &db::routines::list(&mut tx, owner).await.unwrap()[0];
    assert_eq!(
        (saved.weekdays.as_slice(), saved.month_day),
        (&[1][..], None)
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn hari_baru_terisi_sendiri_dan_yang_lewat_dilepas() {
    let (mut tx, owner) = begin().await;
    let now = here("23T05:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    routines::save(&mut tx, owner, None, sport(&EVERY_DAY, "06:00"), now)
        .await
        .unwrap();
    assert_eq!(starts(&mut tx, owner).await.len(), 32);
    assert!(plan::keep_up(&mut tx, owner, now).await.unwrap().is_none());

    let evening = here("23T22:30");
    plan::keep_up(&mut tx, owner, evening).await.unwrap();
    let moved = starts(&mut tx, owner).await;
    assert!(moved.iter().all(|start| *start > at("24T00:00")));

    let tomorrow = here("24T00:01");
    let stuck = plan::keep_up(&mut tx, owner, tomorrow).await.unwrap();
    assert_eq!(stuck.unwrap(), []);
    let filled = starts(&mut tx, owner).await;
    assert_eq!(filled.first(), Some(&at("24T06:00")));
    assert_eq!(filled.last(), Some(&(at("24T06:00") + Duration::days(31))));
    let active = db::tasks::list(&mut tx, owner, TaskStatus::Active)
        .await
        .unwrap();
    assert_eq!(active.len(), 32);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn terlewat_pindah_di_hari_yang_sama() {
    let (mut tx, owner) = begin().await;
    let now = here("23T05:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    routines::save(&mut tx, owner, None, sport(&[3], "06:00"), now)
        .await
        .unwrap();
    plan::keep_up(&mut tx, owner, here("23T07:00"))
        .await
        .unwrap();
    assert_eq!(first_week(&mut tx, owner).await, [at("23T07:00")]);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn satu_hari_bisa_dipindah_atau_dilewati_tanpa_mengubah_lainnya() {
    let (mut tx, owner) = begin().await;
    let now = here("23T05:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    routines::save(&mut tx, owner, None, sport(&[3, 4, 5], "06:00"), now)
        .await
        .unwrap();
    let ids: Vec<Uuid> = blocks(&mut tx, owner)
        .await
        .iter()
        .map(|block| block.task_id)
        .collect();
    let later = TaskPatch {
        fixed_start: Some(Some(at("26T07:00"))),
        ..TaskPatch::default()
    };
    plan::update(&mut tx, owner, ids[1], &later, now)
        .await
        .unwrap();
    plan::remove(&mut tx, owner, ids[2], now).await.unwrap();
    assert_eq!(
        first_week(&mut tx, owner).await,
        [at("23T06:00"), at("26T07:00")]
    );

    let first = blocks(&mut tx, owner).await[0].id;
    plan::act(&mut tx, owner, first, BlockAction::Done, here("23T06:10"))
        .await
        .unwrap();
    plan::keep_up(&mut tx, owner, here("24T00:01"))
        .await
        .unwrap();
    assert_eq!(first_week(&mut tx, owner).await, [at("26T07:00")]);

    let id = only(&mut tx, owner).await;
    routines::remove(&mut tx, owner, id, here("24T00:02"))
        .await
        .unwrap();
    assert!(blocks(&mut tx, owner).await.is_empty());
    let done = db::tasks::list(&mut tx, owner, TaskStatus::Done)
        .await
        .unwrap();
    assert_eq!(done.len(), 1);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn bentrok_disebut_harinya_dan_dicarikan_jam_di_hari_itu() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    let mut busy = daily();
    busy.busy_times = vec![BusyWindow {
        label: "Kuliah".to_owned(),
        weekday: 5,
        start_time: "10:00".parse().unwrap(),
        end_time: "12:00".parse().unwrap(),
    }];
    settings::save(&mut tx, owner, &busy, now).await.unwrap();
    let answer = routines::save(&mut tx, owner, None, sport(&[4, 5], "10:00"), now)
        .await
        .unwrap();
    assert!(answer.reply.ends_with(
        "Belum dapat jadwal: jamnya bentrok sama Kuliah pada Jumat, 25 Des, dan 4 hari lain."
    ));
    let blocked = db::tasks::list(&mut tx, owner, TaskStatus::Active)
        .await
        .unwrap()
        .into_iter()
        .find(|task| task.scheduled_at.is_none())
        .unwrap();
    let warned = stuck(&db::plan::load(&mut tx, owner, now).await.unwrap());
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0].task.id, blocked.id);
    plan::arrange(&mut tx, owner, blocked.id, Choice::AnyTime, now)
        .await
        .unwrap();
    assert_eq!(
        first_week(&mut tx, owner).await,
        [at("24T10:00"), at("25T05:00")]
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn pengingat_rutin_tidak_langsung_gencar_dan_ai_tahu_jamnya() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    routines::save(&mut tx, owner, None, sport(&[4], "10:00"), now)
        .await
        .unwrap();
    let levels: Vec<i16> =
        sqlx::query_scalar("select distinct level from notifications where user_id = $1")
            .bind(owner)
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    assert_eq!(levels, [0]);

    let (fake, ai) = FakeAi::start(&[
        r#"{"items":[{"action":"update","task_id":1,"fixed_start":"2026-12-24T11:00:00+07:00"}]}"#,
    ])
    .await;
    let answer = schenary_api::services::messages::handle(
        &mut tx,
        &ai,
        owner,
        "olahraga besok undur sejam",
        schenary_api::domain::model::MsgMode::Voice,
        now,
    )
    .await
    .unwrap();
    assert!(answer.reply.starts_with("Olahraga kujadwalin besok 11.00"));
    let sent = fake.requests.lock().unwrap()[0]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(sent.contains(r#""jadwal":"2026-12-24T10:00""#));
    assert!(sent.contains(r#""start_time":"10:00""#));

    let missing = routines::remove(&mut tx, owner, Uuid::nil(), now).await;
    assert!(matches!(missing, Err(AppError::RoutineNotFound)));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn rutinitas_di_luar_jam_aktif_ditolak() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    let refused = routines::save(&mut tx, owner, None, sport(&EVERY_DAY, "03:00"), now).await;
    assert!(matches!(refused, Err(AppError::Invalid(_))));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn pindah_zona_menggeser_rutinitas_tapi_tidak_janji_tetap() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    routines::save(&mut tx, owner, None, sport(&[4], "10:00"), now)
        .await
        .unwrap();
    let meeting =
        r#"{"items":[{"action":"new","title":"Rapat","fixed_start":"2026-12-25T14:00:00+07:00"}]}"#;
    say(&mut tx, owner, meeting, now).await;

    let zone = settings::save_zone(&mut tx, owner, "Asia/Makassar", now)
        .await
        .unwrap();
    assert_eq!(db::settings::zone(&mut tx, owner).await.unwrap(), zone);
    assert_eq!(
        first_week(&mut tx, owner).await,
        [at("24T09:00"), at("25T14:00")]
    );
    let unknown = settings::save_zone(&mut tx, owner, "Asia/Atlantis", now).await;
    assert!(matches!(unknown, Err(AppError::Invalid(_))));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn tugas_jadi_rutinitas_lalu_kembali_jadi_jadwal_tetap() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    let meeting =
        r#"{"items":[{"action":"new","title":"Rapat","fixed_start":"2026-12-25T14:00:00+07:00"}]}"#;
    let task = say(&mut tx, owner, meeting, now).await.created[0];

    let early = routines::repeat(&mut tx, owner, task, sport(&EVERY_DAY, "03:00"), now).await;
    assert!(matches!(early, Err(AppError::Invalid(_))));
    assert_eq!(starts(&mut tx, owner).await, [at("25T14:00")]);

    let repeated = routines::repeat(&mut tx, owner, task, sport(&EVERY_DAY, "10:00"), now)
        .await
        .unwrap();
    assert!(repeated.reply.starts_with("Olahraga jadi rutinitas"));
    let coming = blocks(&mut tx, owner).await;
    assert_eq!(coming.len(), 32);
    assert!(coming.iter().all(|block| block.title == "Olahraga"));
    let again =
        routines::repeat(&mut tx, owner, coming[0].task_id, sport(&[1], "10:00"), now).await;
    assert!(matches!(again, Err(AppError::NotFound)));

    let once = TaskPatch {
        starts_on: Some("2026-12-26".parse().ok()),
        due_at: Some(None),
        fixed_start: Some(Some(at("26T11:00"))),
        ..TaskPatch::default()
    };
    let outside = TaskPatch {
        fixed_start: Some(Some(at("26T03:00"))),
        ..once.clone()
    };
    let refused = routines::keep_one(&mut tx, owner, coming[1].task_id, &outside, now).await;
    assert!(matches!(refused, Err(AppError::Invalid(_))));
    assert_eq!(starts(&mut tx, owner).await.len(), 32);

    let kept = routines::keep_one(&mut tx, owner, coming[1].task_id, &once, now)
        .await
        .unwrap();
    assert!(kept.reply.contains("Rutinitas Olahraga udah kustop."));
    assert_eq!(starts(&mut tx, owner).await, [at("26T11:00")]);
    let left = &db::tasks::list(&mut tx, owner, TaskStatus::Active)
        .await
        .unwrap()[0];
    assert_eq!((left.id, left.routine_id), (coming[1].task_id, None));
    assert_eq!(left.timing(), Some(Timing::Fixed));
    assert!(db::routines::list(&mut tx, owner).await.unwrap().is_empty());
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn banyak_rutinitas_tidak_menutupi_tugas_biasa() {
    let (mut tx, owner) = begin().await;
    let now = here("23T08:00");
    settings::save(&mut tx, owner, &daily(), now).await.unwrap();
    for hour in 10..18 {
        let start = format!("{hour}:00");
        routines::save(&mut tx, owner, None, sport(&EVERY_DAY, &start), now)
            .await
            .unwrap();
    }
    let task = say(
        &mut tx,
        owner,
        r#"{"items":[{"action":"new","title":"Skripsi"}]}"#,
        now,
    )
    .await
    .created[0];
    let active = db::tasks::list(&mut tx, owner, TaskStatus::Active)
        .await
        .unwrap();
    assert_eq!(active.len(), 8 * 32 + 1);
    assert_eq!(active[0].id, task);
    let context = db::messages::load_context(&mut tx, owner, "skripsi", now)
        .await
        .unwrap();
    assert_eq!(context.tasks[0].id, task);
    assert!(
        context
            .tasks
            .iter()
            .all(|task| task.due_at.is_none_or(|due| due < at("30T08:00")))
    );
    tx.rollback().await.unwrap();
}
