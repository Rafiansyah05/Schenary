use sqlx::PgConnection;
use uuid::Uuid;

use crate::push::Subscription;

pub async fn save(
    conn: &mut PgConnection,
    owner: Uuid,
    subscription: &Subscription,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into push_subscriptions (user_id, endpoint, p256dh, auth)
         values ($1, $2, $3, $4)
         on conflict (endpoint) do update set p256dh = excluded.p256dh, auth = excluded.auth
         where push_subscriptions.user_id = $1",
    )
    .bind(owner)
    .bind(&subscription.endpoint)
    .bind(&subscription.p256dh)
    .bind(&subscription.auth)
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn list(conn: &mut PgConnection, owner: Uuid) -> sqlx::Result<Vec<Subscription>> {
    sqlx::query_as("select endpoint, p256dh, auth from push_subscriptions where user_id = $1")
        .bind(owner)
        .fetch_all(conn)
        .await
}

pub async fn delete(
    conn: &mut PgConnection,
    owner: Uuid,
    endpoints: &[String],
) -> sqlx::Result<()> {
    sqlx::query("delete from push_subscriptions where user_id = $1 and endpoint = any($2)")
        .bind(owner)
        .bind(endpoints)
        .execute(conn)
        .await
        .map(|_| ())
}
