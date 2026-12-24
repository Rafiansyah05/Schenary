use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use thiserror::Error;

use crate::{audio::AudioError, speech::SpeechError};

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Sesi berakhir. Masuk lagi.")]
    Unauthorized,
    #[error("Tugas tidak ditemukan.")]
    NotFound,
    #[error("Rutinitas tidak ditemukan.")]
    RoutineNotFound,
    #[error("Jadwal ini sudah berubah. Muat ulang.")]
    Stale,
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Pesan belum terbaca. Kirim lagi.")]
    Ai(String),
    #[error("Rekaman tidak terbaca. Rekam lagi.")]
    Audio(#[from] AudioError),
    #[error("Layanan suara sedang bermasalah. Kirim lagi.")]
    Speech(#[from] SpeechError),
    #[error("{cause}")]
    AfterHearing { heard: String, cause: Box<AppError> },
    #[error("Server sedang bermasalah. Coba lagi.")]
    Database(#[from] sqlx::Error),
}

impl AppError {
    fn status(&self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::NotFound | Self::RoutineNotFound => StatusCode::NOT_FOUND,
            Self::Stale => StatusCode::CONFLICT,
            Self::Invalid(_) | Self::Audio(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Ai(_) | Self::Speech(_) => StatusCode::BAD_GATEWAY,
            Self::AfterHearing { cause, .. } => cause.status(),
            Self::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl AppError {
    fn log(&self) {
        match self {
            Self::Ai(cause) => tracing::warn!(%cause, "panggilan AI gagal"),
            Self::Audio(cause) => tracing::warn!(%cause, "rekaman gagal diubah"),
            Self::Speech(cause) => tracing::warn!(%cause, "layanan suara gagal"),
            Self::Database(cause) => tracing::error!(%cause, "query gagal"),
            Self::AfterHearing { cause, .. } => cause.log(),
            _ => {}
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        self.log();
        let mut body = json!({ "error": self.to_string() });
        if let Self::AfterHearing { heard, .. } = &self {
            body["heard"] = json!(heard);
        }
        (self.status(), Json(body)).into_response()
    }
}
