use std::{convert::Infallible, time::Duration};

use axum::{
    extract::{Request, State},
    http::Method,
    middleware::Next,
    response::{
        Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::{Stream, StreamExt, stream};
use tokio::sync::broadcast::error::RecvError;

use crate::{changes::Change, state::AppState};

pub const CLIENT_HEADER: &str = "x-client-id";
const KEEP_ALIVE: Duration = Duration::from_secs(20);
const LIFETIME: Duration = Duration::from_secs(1800);

pub async fn listen(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let changes = stream::unfold(state.changes.subscribe(), |mut changes| async {
        let event = match changes.recv().await {
            Ok(Change::Data { client }) => Event::default().event("changed").data(client),
            Ok(Change::Notice(notice)) => Event::default().event("notice").data(notice),
            Err(RecvError::Lagged(_)) => Event::default().event("changed").data(""),
            Err(RecvError::Closed) => return None,
        };
        Some((Ok(event), changes))
    });
    let opened = stream::once(async { Ok(Event::default().event("ready").data("")) });
    let events = opened
        .chain(changes)
        .take_until(Box::pin(tokio::time::sleep(LIFETIME)));
    Sse::new(events).keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
}

pub async fn announce(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let changing = request.method() != Method::GET;
    let client = request
        .headers()
        .get(CLIENT_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| value.len() <= 64)
        .unwrap_or_default()
        .to_owned();
    let response = next.run(request).await;
    if changing && response.status().is_success() {
        state.announce(&client);
    }
    response
}
