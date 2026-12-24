use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use thiserror::Error;

use crate::{ai::contract::ContractError, audio::AudioError, speech::SpeechError};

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
    #[error("Pesan belum terbaca. Kirim lagi.")]
    Unread(ContractError),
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
            Self::Ai(_) | Self::Unread(_) | Self::Speech(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::AfterHearing { cause, .. } => cause.status(),
            Self::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl AppError {
    fn log(&self) {
        match self {
            Self::Ai(cause) => tracing::warn!(%cause, "panggilan AI gagal"),
            Self::Unread(cause) => tracing::warn!(%cause, "jawaban AI ditolak"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kode_yang_diganti_cloudflare_tidak_dipakai() {
        for error in [
            AppError::Ai("putus".to_owned()),
            AppError::Unread(ContractError::Routine),
        ] {
            assert_eq!(error.status(), StatusCode::SERVICE_UNAVAILABLE);
        }
    }
}
