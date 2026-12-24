use axum::http::StatusCode;
use chrono::{DateTime, Duration, Utc};
use schenary_api::{
    changes::{Change, Changes},
    db,
    domain::{
        model::{BlockStatus, Task, TaskStatus},
        settings::Quiet,
    },
    services::{
        plan::{self, BlockAction},
        reminders::tick,
        settings,
    },
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    database::begin,
    plan::{add, at, blocks, hours},
    support::{FakePush, push_client},
};

fn changes() -> Changes {
    Changes::new(4)
}

async fn waiting(conn: &mut PgConnection, owner: Uuid) -> Vec<(DateTime<Utc>, i16)> {
    sqlx::query_as(
        "select send_at, level from notifications
         where user_id = $1 and sent_at is null and not cancelled order by send_at",
    )
    .bind(owner)
    .fetch_all(conn)
    .await
    .unwrap()
}

async fn task(conn: &mut PgConnection, owner: Uuid, id: Uuid) -> Task {
    db::tasks::find(conn, owner, id).await.unwrap().unwrap()
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn pengingat_dikirim_sekali_ke_semua_perangkat() {
    let (mut tx, owner) = begin().await;
    let push = push_client();
    let phone = FakePush::start(StatusCode::CREATED).await;
    let removed = FakePush::start(StatusCode::GONE).await;
    for device in [&phone, &removed] {
        db::push::save(&mut tx, owner, &device.subscription())
            .await
            .unwrap();
    }
    add(&mut tx, owner, "Laporan", 60, None).await;
    settings::save(&mut tx, owner, &hours(300), at("23T08:00"))
        .await
        .unwrap();
    assert_eq!(waiting(&mut tx, owner).await, [(at("23T08:50"), 0)]);

    tick(&mut tx, &push, &changes(), owner, at("23T08:49"))
        .await
        .unwrap();
    assert_eq!(phone.received(), 0);
    let changes = changes();
    let mut heard = changes.subscribe();
    tick(&mut tx, &push, &changes, owner, at("23T08:50"))
        .await
        .unwrap();
    let Ok(Change::Notice(notice)) = heard.try_recv() else {
        panic!("pulau tidak diberi tahu");
    };
    assert!(notice.contains("Laporan") && notice.contains("Mulai 10 menit lagi"));
    tick(&mut tx, &push, &changes, owner, at("23T08:51"))
        .await
        .unwrap();
    assert_eq!((phone.received(), removed.received()), (1, 1));
    assert_eq!(
        db::push::list(&mut tx, owner).await.unwrap(),
        [phone.subscription()]
    );
    let headers = phone.headers.lock().unwrap()[0].clone();
    assert_eq!(headers["content-encoding"], "aes128gcm");
    assert!(
        headers["authorization"]
            .to_str()
            .unwrap()
            .starts_with("vapid t=ey")
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn blok_terlewat_pindah_dan_level_naik() {
    let (mut tx, owner) = begin().await;
    let push = push_client();
    let laporan = add(&mut tx, owner, "Laporan", 60, None).await;
    settings::save(&mut tx, owner, &hours(300), at("23T08:00"))
        .await
        .unwrap();
    assert!(
        !tick(&mut tx, &push, &changes(), owner, at("23T10:14"))
            .await
            .unwrap()
    );
    assert!(
        tick(&mut tx, &push, &changes(), owner, at("23T10:15"))
            .await
            .unwrap()
    );

    let after = task(&mut tx, owner, laporan.id).await;
    assert_eq!(after.miss_count, 1);
    let open = blocks(&mut tx, owner).await;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].starts_at, at("23T10:15"));
    let history = db::plan::between(&mut tx, owner, at("23T00:00"), at("24T00:00"))
        .await
        .unwrap();
    assert_eq!(history[0].status, BlockStatus::Missed);

    assert!(
        tick(&mut tx, &push, &changes(), owner, at("23T11:30"))
            .await
            .unwrap()
    );
    assert_eq!(
        waiting(&mut tx, owner).await[..2],
        [(at("23T11:45"), 2), (at("23T12:00"), 2)]
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn jam_pilihan_yang_terlewat_dicarikan_waktu_lain() {
    let (mut tx, owner) = begin().await;
    let push = push_client();
    settings::save(&mut tx, owner, &hours(300), at("23T08:00"))
        .await
        .unwrap();
    let rapat = add(&mut tx, owner, "Rapat", 60, None).await;
    let patch = schenary_api::domain::model::TaskPatch {
        fixed_start: Some(Some(at("23T19:00"))),
        ..Default::default()
    };
    plan::update(&mut tx, owner, rapat.id, &patch, at("23T08:00"))
        .await
        .unwrap();
    tick(&mut tx, &push, &changes(), owner, at("23T20:15"))
        .await
        .unwrap();
    assert_eq!(task(&mut tx, owner, rapat.id).await.fixed_start, None);
    assert_eq!(blocks(&mut tx, owner).await[0].starts_at, at("24T09:00"));
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn deadline_terancam_memberi_tahu_tanpa_memaksa() {
    let (mut tx, owner) = begin().await;
    let push = push_client();
    let phone = FakePush::start(StatusCode::CREATED).await;
    db::push::save(&mut tx, owner, &phone.subscription())
        .await
        .unwrap();
    add(&mut tx, owner, "Slide", 120, Some("23T11:30")).await;
    settings::save(&mut tx, owner, &hours(300), at("23T08:00"))
        .await
        .unwrap();
    tick(&mut tx, &push, &changes(), owner, at("23T11:15"))
        .await
        .unwrap();
    assert!(blocks(&mut tx, owner).await.is_empty());
    assert_eq!(phone.received(), 1);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn kerjakan_selesai_dan_hapus_menghentikan_pengingat() {
    let (mut tx, owner) = begin().await;
    let now = at("23T08:00");
    add(&mut tx, owner, "A", 60, Some("23T17:00")).await;
    add(&mut tx, owner, "B", 60, Some("23T17:00")).await;
    settings::save(&mut tx, owner, &hours(300), now)
        .await
        .unwrap();
    assert_eq!(waiting(&mut tx, owner).await.len(), 20);
    let open = blocks(&mut tx, owner).await;
    plan::act(&mut tx, owner, open[0].id, BlockAction::Start, now)
        .await
        .unwrap();
    assert_eq!(waiting(&mut tx, owner).await.len(), 10);
    plan::act(&mut tx, owner, open[1].id, BlockAction::Done, now)
        .await
        .unwrap();
    assert!(waiting(&mut tx, owner).await.is_empty());
    assert_eq!(
        task(&mut tx, owner, open[0].task_id).await.status,
        TaskStatus::Active
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn tunda_dan_jam_tenang_mengubah_waktu_pengingat_saja() {
    let (mut tx, owner) = begin().await;
    let now = at("23T08:00");
    add(&mut tx, owner, "Laporan", 60, None).await;
    settings::save(&mut tx, owner, &hours(300), now)
        .await
        .unwrap();
    let block = blocks(&mut tx, owner).await[0].clone();
    plan::act(&mut tx, owner, block.id, BlockAction::Snooze, now)
        .await
        .unwrap();
    assert_eq!(waiting(&mut tx, owner).await, [(at("23T09:20"), 0)]);

    let mut morning = hours(300);
    morning.quiet = Quiet {
        enabled: true,
        start: "09:00".parse().unwrap(),
        end: "09:25".parse().unwrap(),
    };
    settings::save(&mut tx, owner, &morning, now).await.unwrap();
    assert_eq!(waiting(&mut tx, owner).await, [(at("23T09:25"), 0)]);
    assert_eq!(
        blocks(&mut tx, owner).await[0].starts_at,
        block.starts_at + Duration::minutes(30)
    );
    let (_, stored) = db::settings::load(&mut tx, owner).await.unwrap();
    assert_eq!(stored, morning);
    tx.rollback().await.unwrap();
}
