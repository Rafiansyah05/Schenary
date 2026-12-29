use axum::{
    Json,
    extract::{Multipart, State},
};
use serde::{Deserialize, Serialize};

use crate::{
    audio,
    domain::{model::MsgMode, reply},
    error::AppError,
    services::{answer::Answer, messages::handle},
    state::AppState,
};

const MAX_CHARS: usize = 2000;
const UNREADABLE: AppError = AppError::Invalid("Rekaman tidak terbaca. Rekam lagi.");

#[derive(Deserialize)]
pub struct TextInput {
    text: String,
    #[serde(default = "typed")]
    source: MsgMode,
}

#[derive(Serialize)]
pub struct VoiceAnswer {
    heard: Option<String>,
    #[serde(flatten)]
    answer: Answer,
}

fn typed() -> MsgMode {
    MsgMode::Text
}

pub fn written(text: &str) -> Result<&str, AppError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AppError::Invalid("Pesan masih kosong."));
    }
    if text.chars().count() > MAX_CHARS {
        return Err(AppError::Invalid("Pesan terlalu panjang."));
    }
    Ok(text)
}

async fn answer(state: &AppState, text: &str, source: MsgMode) -> Result<Answer, AppError> {
    let mut conn = state.pool.acquire().await?;
    let now = state.now(&mut conn).await?;
    handle(&mut conn, &state.ai, state.owner, text, source, now).await
}

pub async fn text(
    State(state): State<AppState>,
    Json(input): Json<TextInput>,
) -> Result<Json<Answer>, AppError> {
    let text = written(&input.text)?;
    answer(&state, text, input.source).await.map(Json)
}

pub async fn voice(
    State(state): State<AppState>,
    mut form: Multipart,
) -> Result<Json<VoiceAnswer>, AppError> {
    let field = form.next_field().await.map_err(|_| UNREADABLE)?;
    let recording = field
        .ok_or(UNREADABLE)?
        .bytes()
        .await
        .map_err(|_| UNREADABLE)?;
    let wav = audio::to_wav(&recording).await?;
    drop(recording);
    let Some(heard) = state.speech.listen(wav).await? else {
        return Ok(Json(VoiceAnswer {
            heard: None,
            answer: Answer::text(reply::NOT_HEARD, MsgMode::Text),
        }));
    };
    match answer(&state, &heard, MsgMode::Voice).await {
        Ok(answer) => Ok(Json(VoiceAnswer {
            heard: Some(heard),
            answer,
        })),
        Err(cause) => Err(AppError::AfterHearing {
            heard,
            cause: Box::new(cause),
        }),
    }
}
