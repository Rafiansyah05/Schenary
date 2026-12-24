use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderName, header},
};
use serde::Deserialize;

use super::messages::written;
use crate::{
    db,
    domain::{settings::Voice, spoken::spoken},
    error::AppError,
    state::AppState,
};

#[derive(Deserialize)]
pub struct SpeakInput {
    text: String,
    voice: Option<Voice>,
}

type Audio = ([(HeaderName, &'static str); 1], Bytes);

pub async fn speak(
    State(state): State<AppState>,
    Json(input): Json<SpeakInput>,
) -> Result<Audio, AppError> {
    let text = written(&input.text)?;
    let mut conn = state.pool.acquire().await?;
    let (name, saved) = db::settings::voice(&mut conn, state.owner).await?;
    drop(conn);
    let voice = input.voice.unwrap_or(saved);
    voice.check().map_err(AppError::Invalid)?;
    let audio = state.speech.speak(&spoken(text), &name, voice).await?;
    Ok(([(header::CONTENT_TYPE, "audio/mpeg")], audio))
}
