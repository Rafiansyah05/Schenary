use std::{str::FromStr, sync::Arc, time::Duration};

use chrono::Utc;
use chrono_tz::Tz;
use sqlx::{
    PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use tokio::sync::{RwLock, broadcast};
use uuid::Uuid;

use crate::{
    ai::client::AiClient,
    auth::JwtVerifier,
    changes::{Change, Changes},
    config::{Config, ConfigError},
    db,
    domain::time::Local,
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
    zone: Arc<RwLock<Option<Tz>>>,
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
            zone: Arc::default(),
        })
    }

    pub async fn now(&self, conn: &mut PgConnection) -> sqlx::Result<Local> {
        let known = *self.zone.read().await;
        let zone = match known {
            Some(zone) => zone,
            None => {
                let zone = db::settings::zone(conn, self.owner).await?;
                self.move_to(zone).await;
                zone
            }
        };
        Ok(Utc::now().with_timezone(&zone))
    }

    pub async fn move_to(&self, zone: Tz) {
        *self.zone.write().await = Some(zone);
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
