use std::env;

use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("env {0} belum diisi")]
    Missing(&'static str),
    #[error("env {0} formatnya salah")]
    Invalid(&'static str),
}

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub supabase_url: String,
    pub owner_user_id: Uuid,
    pub deepseek_api_key: String,
    pub deepseek_base_url: String,
    pub azure_speech_key: String,
    pub azure_speech_region: String,
    pub azure_speech_base_url: Option<String>,
    pub vapid_private_key: String,
    pub vapid_public_key: String,
    pub allowed_origin: String,
    pub bind_addr: String,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            supabase_url: required("SUPABASE_URL")?.trim_end_matches('/').to_owned(),
            owner_user_id: required("OWNER_USER_ID")?
                .parse()
                .map_err(|_| ConfigError::Invalid("OWNER_USER_ID"))?,
            deepseek_api_key: required("DEEPSEEK_API_KEY")?,
            deepseek_base_url: optional("DEEPSEEK_BASE_URL", "https://api.deepseek.com"),
            azure_speech_key: required("AZURE_SPEECH_KEY")?,
            azure_speech_region: required("AZURE_SPEECH_REGION")?,
            azure_speech_base_url: read("AZURE_SPEECH_BASE_URL"),
            vapid_private_key: required("VAPID_PRIVATE_KEY")?,
            vapid_public_key: required("VAPID_PUBLIC_KEY")?,
            allowed_origin: required("ALLOWED_ORIGIN")?.trim_end_matches('/').to_owned(),
            bind_addr: optional("BIND_ADDR", "127.0.0.1:8080"),
        })
    }
}

fn required(name: &'static str) -> Result<String, ConfigError> {
    read(name).ok_or(ConfigError::Missing(name))
}

fn optional(name: &'static str, default: &str) -> String {
    read(name).unwrap_or_else(|| default.to_owned())
}

fn read(name: &'static str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
