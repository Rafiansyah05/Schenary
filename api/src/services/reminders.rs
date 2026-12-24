use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use futures_util::future::join_all;
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use super::plan;
use crate::{
    changes::{Change, Changes},
    db::{
        self,
        reminders::{Due, Planned},
    },
    domain::{reminder::is_quiet, reply},
    error::AppError,
    push::{PushClient, PushError, Subscription},
};

const EXPIRED_AFTER_MINUTES: i64 = 10;
const ATTEMPTS: u32 = 3;
const RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(2);

#[derive(Debug, Serialize)]
struct Notice {
    title: String,
    body: String,
    tag: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<Uuid>,
}

pub async fn sync(conn: &mut PgConnection, owner: Uuid, now: DateTime<Utc>) -> sqlx::Result<()> {
    let quiet = db::settings::quiet(conn, owner).await?;
    let planned: Vec<Planned> = db::reminders::upcoming(conn, owner, now)
        .await?
        .iter()
        .flat_map(|upcoming| {
            upcoming
                .slot
                .times(&quiet, now)
                .into_iter()
                .map(|send_at| Planned {
                    block_id: upcoming.block_id,
                    send_at,
                    level: upcoming.slot.level(),
                })
        })
        .collect();
    db::reminders::replace(conn, owner, &planned).await
}

pub async fn tick(
    conn: &mut PgConnection,
    push: &PushClient,
    changes: &Changes,
    owner: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, AppError> {
    let mut notices: Vec<Notice> = latest(db::reminders::claim(conn, owner, now).await?, now)
        .into_iter()
        .map(|due| Notice {
            body: reply::reminder(due.starts_at, due.ends_at, now),
            title: due.title,
            tag: due.block_id,
            block: Some(due.block_id),
        })
        .collect();
    let missed = plan::reschedule_missed(conn, owner, now).await?;
    if let Some(stuck) = missed.as_ref().filter(|stuck| !stuck.is_empty())
        && !is_quiet(&db::settings::quiet(conn, owner).await?, now)
    {
        notices.extend(stuck.iter().map(|task| Notice {
            title: task.title.clone(),
            body: reply::MISSED_WITHOUT_ROOM.to_owned(),
            tag: task.id,
            block: None,
        }));
    }
    let payloads: Vec<String> = notices
        .iter()
        .filter_map(|notice| serde_json::to_string(notice).ok())
        .collect();
    for payload in &payloads {
        changes.send(Change::Notice(payload.clone())).ok();
    }
    deliver(conn, push, owner, &payloads).await?;
    Ok(missed.is_some())
}

fn latest(due: Vec<Due>, now: DateTime<Utc>) -> Vec<Due> {
    let mut newest: BTreeMap<Uuid, Due> = BTreeMap::new();
    for one in due {
        if one.send_at < now - Duration::minutes(EXPIRED_AFTER_MINUTES) {
            continue;
        }
        if newest
            .get(&one.block_id)
            .is_none_or(|known| known.send_at < one.send_at)
        {
            newest.insert(one.block_id, one);
        }
    }
    newest.into_values().collect()
}

async fn deliver(
    conn: &mut PgConnection,
    push: &PushClient,
    owner: Uuid,
    payloads: &[String],
) -> Result<(), AppError> {
    if payloads.is_empty() {
        return Ok(());
    }
    let devices = db::push::list(conn, owner).await?;
    let sending = payloads.iter().flat_map(|payload| {
        devices
            .iter()
            .map(move |device| send(push, device, payload))
    });
    let gone: Vec<String> = join_all(sending).await.into_iter().flatten().collect();
    if !gone.is_empty() {
        db::push::delete(conn, owner, &gone).await?;
    }
    Ok(())
}

async fn send(push: &PushClient, device: &Subscription, payload: &str) -> Option<String> {
    for attempt in 1..=ATTEMPTS {
        match push.send(device, payload.as_bytes()).await {
            Ok(()) => return None,
            Err(PushError::Gone | PushError::Key) => return Some(device.endpoint.clone()),
            Err(cause) => {
                tracing::warn!(%cause, attempt, "push gagal");
                if attempt < ATTEMPTS {
                    tokio::time::sleep(RETRY_AFTER * attempt).await;
                }
            }
        }
    }
    None
}
