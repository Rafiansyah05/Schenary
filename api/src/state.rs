use std::{str::FromStr, sync::Arc, time::Duration};

use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::{
    ai::client::AiClient,
    auth::JwtVerifier,
    changes::{Change, Changes},
    config::{Config, ConfigError},
    push::PushClient,
    speech::SpeechClient,
};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub ai: AiClient,
    pub speech: SpeechClient,
    pub push: PushClient,
    pub changes: Changes,
    pub verifier: Arc<JwtVerifier>,
    pub owner: Uuid,
    pub allowed_origin: String,
}

impl AppState {
    pub fn new(config: Config) -> Result<Self, ConfigError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| ConfigError::Invalid("klien HTTP"))?;
        Ok(Self {
            pool: connect(&config.database_url)?,
            ai: AiClient::new(
                http.clone(),
                &config.deepseek_base_url,
                config.deepseek_api_key,
            ),
            speech: SpeechClient::new(
                http.clone(),
                config.azure_speech_base_url.as_deref(),
                &config.azure_speech_region,
                config.azure_speech_key,
            ),
            push: PushClient::new(
                http.clone(),
                &config.vapid_private_key,
                &config.vapid_public_key,
                &config.allowed_origin,
            )?,
            changes: broadcast::channel(16).0,
            verifier: Arc::new(JwtVerifier::new(
                http,
                &config.supabase_url,
                config.owner_user_id,
            )),
            owner: config.owner_user_id,
            allowed_origin: config.allowed_origin,
        })
    }

    pub fn announce(&self, client: &str) {
        self.changes
            .send(Change::Data {
                client: client.to_owned(),
            })
            .ok();
    }
}

pub fn connect(database_url: &str) -> Result<PgPool, ConfigError> {
    let options = PgConnectOptions::from_str(database_url)
        .map_err(|_| ConfigError::Invalid("DATABASE_URL"))?
        .ssl_mode(PgSslMode::Require);
    Ok(PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        .test_before_acquire(false)
        .connect_lazy_with(options))
}
