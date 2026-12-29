use crate::{plan::wib, support::FakeAi};
use chrono::{DateTime, Utc};
use schenary_api::{
    db::{self, usage::Totals},
    domain::{
        model::{MsgMode, NewTask, TaskPatch, TaskStatus},
        time::{Local, month_start},
    },
    error::AppError,
    services::messages::handle,
    state::connect,
};
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

pub async fn begin() -> (Transaction<'static, Postgres>, Uuid) {
    dotenvy::dotenv().ok();
    let pool = connect(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    let owner = std::env::var("OWNER_USER_ID").unwrap().parse().unwrap();
    let mut tx = pool.begin().await.unwrap();
    sqlx::raw_sql("set local lock_timeout = '45s'")
        .execute(&mut *tx)
        .await
        .unwrap();
    for query in [
        "delete from tasks where user_id = $1",
        "delete from routines where user_id = $1",
        "delete from messages where user_id = $1",
        "delete from clarifications where user_id = $1",
        "delete from settings where user_id = $1",
        "delete from work_hours where user_id = $1",
        "delete from busy_times where user_id = $1",
        "delete from push_subscriptions where user_id = $1",
    ] {
        sqlx::query(query)
            .bind(owner)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    (tx, owner)
}

fn now() -> Local {
    wib("2026-12-23T07:00:00Z".parse().unwrap())
}

async fn count(conn: &mut PgConnection, owner: Uuid) -> i64 {
    sqlx::query_scalar("select count(*) from ai_usage where user_id = $1")
        .bind(owner)
        .fetch_one(conn)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn tugas_baru_lalu_deadline_diperbarui_tanpa_dobel() {
    let (mut tx, owner) = begin().await;
    let (_, ai) = FakeAi::start(&[
        r#"{"items":[{"action":"new","title":"Laporan","fixed_start":"2026-12-24T15:00:00+07:00","duration_min":120}]}"#,
        r#"{"items":[{"action":"update","task_id":1,"due_at":"2026-12-25T23:59:00+07:00"}]}"#,
    ])
    .await;
    let first = handle(
        &mut tx,
        &ai,
        owner,
        "Besok sore kerjain laporan 2 jam",
        MsgMode::Text,
        now(),
    )
    .await
    .unwrap();
    assert_eq!(first.reply, "Laporan udah kucatat, mulai besok 15.00.");
    assert_eq!(first.tasks[0].duration_min, 120);

    let second = handle(
        &mut tx,
        &ai,
        owner,
        "Deadline-nya jadi Jumat",
        MsgMode::Text,
        now(),
    )
    .await
    .unwrap();
    assert_eq!(second.tasks[0].id, first.tasks[0].id);
    let active = db::tasks::list(&mut tx, owner, TaskStatus::Active)
        .await
        .unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(
        active[0].due_at,
        Some("2026-12-25T16:59:00Z".parse().unwrap())
    );
    assert_eq!(active[0].fixed_start, first.tasks[0].fixed_start);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn perintah_aturan_tidak_memanggil_ai() {
    let (mut tx, owner) = begin().await;
    let (fake, ai) = FakeAi::start(&[]).await;
    let before = count(&mut tx, owner).await;
    handle(&mut tx, &ai, owner, "selesai", MsgMode::Text, now())
        .await
        .unwrap();
    let answer = handle(
        &mut tx,
        &ai,
        owner,
        "jawab pakai suara",
        MsgMode::Text,
        now(),
    )
    .await
    .unwrap();
    assert_eq!(answer.mode, MsgMode::Voice);
    let next = handle(
        &mut tx,
        &ai,
        owner,
        "hari ini ada apa",
        MsgMode::Text,
        now(),
    )
    .await
    .unwrap();
    assert_eq!(next.mode, MsgMode::Voice);
    assert_eq!(fake.calls(), 0);
    assert_eq!(count(&mut tx, owner).await, before);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn bertanya_paling_banyak_dua_putaran() {
    let (mut tx, owner) = begin().await;
    let ask = r#"{"items":[{"action":"new","title":"Laporan"}],"question":"Deadline-nya kapan?"}"#;
    let (fake, ai) = FakeAi::start(&[ask, ask, ask]).await;
    for _ in 0..2 {
        let answer = handle(&mut tx, &ai, owner, "ingetin laporan", MsgMode::Text, now())
            .await
            .unwrap();
        assert!(answer.asking);
        assert!(answer.tasks.is_empty());
    }
    let last = handle(&mut tx, &ai, owner, "terserah", MsgMode::Text, now())
        .await
        .unwrap();
    assert!(!last.asking);
    assert_eq!(last.tasks.len(), 1);
    let prompt = fake.requests.lock().unwrap()[2]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(prompt.contains(r#""boleh_bertanya":false"#));
    assert!(prompt.contains("Deadline-nya kapan?"));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn pertanyaan_yang_macet_dibuang_dan_pesan_tetap_terbaca() {
    let (mut tx, owner) = begin().await;
    let ask = r#"{"items":[],"routines":[{"action":"new","title":"Jatuh tempo","weekdays":[25]}],"question":"Jam berapa?"}"#;
    let stuck = r#"{"items":[],"routines":[{"action":"new","title":"Jatuh tempo","weekdays":[25],"start_time":"09:00"}]}"#;
    let fresh = r#"{"items":[{"action":"new","title":"Baca"}]}"#;
    let (fake, ai) = FakeAi::start(&[ask, ask, stuck, stuck, fresh, fresh]).await;
    for text in ["jatuh tempo tiap tanggal 25", "halo"] {
        let answer = handle(&mut tx, &ai, owner, text, MsgMode::Text, now())
            .await
            .unwrap();
        assert!(answer.asking);
    }
    for calls in [5, 6] {
        let answer = handle(&mut tx, &ai, owner, "baca buku", MsgMode::Text, now())
            .await
            .unwrap();
        assert_eq!(answer.reply, "Baca udah kucatat.");
        assert_eq!(fake.calls(), calls);
    }
    let prompt = fake.requests.lock().unwrap()[4]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(prompt.contains(r#""pertanyaan_tertunda":null"#));
    assert!(prompt.contains(r#""boleh_bertanya":true"#));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn jawaban_ai_rusak_diulang_sekali_dan_tetap_dicatat() {
    let (mut tx, owner) = begin().await;
    let before = count(&mut tx, owner).await;
    let (_, ai) = FakeAi::start(&["   ", r#"{"items":[{"action":"new","title":"Baca"}]}"#]).await;
    let answer = handle(&mut tx, &ai, owner, "baca buku", MsgMode::Text, now())
        .await
        .unwrap();
    assert_eq!(answer.reply, "Baca udah kucatat.");
    assert_eq!(count(&mut tx, owner).await, before + 2);

    let (fake, broken) = FakeAi::start(&[]).await;
    let error = handle(&mut tx, &broken, owner, "tulis esai", MsgMode::Text, now())
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Unread(_)));
    assert_eq!(fake.calls(), 2);
    let active = db::tasks::list(&mut tx, owner, TaskStatus::Active)
        .await
        .unwrap();
    assert_eq!(active.len(), 1);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn ubah_selesai_aktifkan_dan_hapus() {
    let (mut tx, owner) = begin().await;
    let new = NewTask {
        title: "Esai".to_owned(),
        due_at: Some(now().to_utc()),
        ..NewTask::default()
    };
    let task = db::tasks::insert(&mut tx, owner, &new).await.unwrap();
    assert_eq!((task.duration_min, task.priority), (60, 2));

    let cleared = TaskPatch {
        due_at: Some(None),
        ..TaskPatch::default()
    };
    let task = db::tasks::patch(&mut tx, owner, task.id, &cleared)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(task.due_at, None);
    assert_eq!(task.title, "Esai");

    let done = TaskPatch::status(TaskStatus::Done);
    let task = db::tasks::patch(&mut tx, owner, task.id, &done)
        .await
        .unwrap()
        .unwrap();
    assert!(task.completed_at.is_some());
    let active = TaskPatch::status(TaskStatus::Active);
    let task = db::tasks::patch(&mut tx, owner, task.id, &active)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(task.completed_at, None);

    let stranger = Uuid::nil();
    assert!(
        db::tasks::patch(&mut tx, stranger, task.id, &done)
            .await
            .unwrap()
            .is_none()
    );
    assert!(!db::tasks::delete(&mut tx, stranger, task.id).await.unwrap());
    assert!(db::tasks::delete(&mut tx, owner, task.id).await.unwrap());
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn pemakaian_dihitung_per_bulan_wib() {
    let (mut tx, owner) = begin().await;
    sqlx::query("delete from ai_usage where user_id = $1")
        .bind(owner)
        .execute(&mut *tx)
        .await
        .unwrap();
    for at in [
        "2026-11-30T16:59:59Z",
        "2026-11-30T17:00:00Z",
        "2026-12-23T07:00:00Z",
    ] {
        sqlx::query(
            "insert into ai_usage
                (user_id, model, cache_hit, cache_miss, output_tokens, cost_usd, created_at)
             values ($1, 'tes', 800, 500, 150, 0.25, $2)",
        )
        .bind(owner)
        .bind(at.parse::<DateTime<Utc>>().unwrap())
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    let totals = db::usage::totals(&mut tx, owner, month_start(now())).await;
    let expected = Totals {
        requests: 2,
        tokens: 2900,
        cost_usd: 0.5,
        spent_usd: 0.75,
    };
    assert_eq!(totals.unwrap(), expected);
    tx.rollback().await.unwrap();
}
