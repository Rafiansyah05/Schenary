use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::json;
use thiserror::Error;

use super::cost::Usage;

pub const MODEL: &str = "deepseek-flash";
const MAX_TOKENS: u32 = 600;
const BALANCE_FRESH: Duration = Duration::from_secs(600);
const BALANCE_WITHIN: Duration = Duration::from_secs(5);

#[derive(Debug, Error)]
pub enum AiError {
    #[error("koneksi: {0}")]
    Http(#[from] reqwest::Error),
    #[error("respons tanpa pilihan jawaban")]
    Empty,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatMessage {
    pub role: &'static str,
    pub content: String,
}

#[derive(Debug)]
pub struct Completion {
    pub content: String,
    pub usage: Usage,
}

#[derive(Deserialize)]
struct Response {
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Usage,
}

#[derive(Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Deserialize)]
struct ResponseMessage {
    content: Option<String>,
}

#[derive(Deserialize)]
struct Balance {
    balance_infos: Vec<BalanceInfo>,
}

#[derive(Deserialize)]
struct BalanceInfo {
    currency: String,
    total_balance: String,
}

type KnownBalance = Option<(Instant, Option<f64>)>;

#[derive(Clone)]
pub struct AiClient {
    http: reqwest::Client,
    chat_url: String,
    balance_url: String,
    key: String,
    balance: Arc<Mutex<KnownBalance>>,
}

impl AiClient {
    pub fn new(http: reqwest::Client, base_url: &str, key: String) -> Self {
        Self {
            http,
            chat_url: format!("{base_url}/chat/completions"),
            balance_url: format!("{base_url}/user/balance"),
            key,
            balance: Arc::default(),
        }
    }

    pub async fn balance(&self) -> Result<Option<f64>, AiError> {
        let known = *self.balance.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, usd)) = known.filter(|(at, _)| at.elapsed() < BALANCE_FRESH) {
            return Ok(usd);
        }
        let balance: Balance = self
            .http
            .get(&self.balance_url)
            .bearer_auth(&self.key)
            .timeout(BALANCE_WITHIN)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let usd = balance
            .balance_infos
            .into_iter()
            .find(|info| info.currency == "USD")
            .and_then(|info| info.total_balance.parse().ok());
        *self.balance.lock().unwrap_or_else(PoisonError::into_inner) = Some((Instant::now(), usd));
        Ok(usd)
    }

    pub async fn complete(&self, messages: &[ChatMessage]) -> Result<Completion, AiError> {
        let response: Response = self
            .http
            .post(&self.chat_url)
            .bearer_auth(&self.key)
            .json(&json!({
                "model": MODEL,
                "messages": messages,
                "thinking": { "type": "disabled" },
                "response_format": { "type": "json_object" },
                "max_tokens": MAX_TOKENS,
                "temperature": 0,
                "stream": false,
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let choice = response.choices.into_iter().next().ok_or(AiError::Empty)?;
        Ok(Completion {
            content: choice.message.content.unwrap_or_default(),
            usage: response.usage,
        })
    }
}
