use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use schenary_api::{
    ai::client::AiClient,
    push::{PushClient, Subscription},
};
use serde_json::{Value, json};

pub const VAPID_PRIVATE: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
pub const VAPID_PUBLIC: &str =
    "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";

#[derive(Clone)]
pub struct FakePush {
    status: StatusCode,
    pub headers: Arc<Mutex<Vec<HeaderMap>>>,
    pub url: String,
}

impl FakePush {
    pub async fn start(status: StatusCode) -> Self {
        let headers: Arc<Mutex<Vec<HeaderMap>>> = Arc::default();
        let seen = headers.clone();
        let app = Router::new().route(
            "/device",
            post(move |headers: HeaderMap, body: Bytes| async move {
                assert!(body.len() > 100);
                seen.lock().unwrap().push(headers);
                status
            }),
        );
        let url = format!("{}/device", serve(app).await);
        Self {
            status,
            headers,
            url,
        }
    }

    pub fn subscription(&self) -> Subscription {
        Subscription {
            endpoint: format!("{}?{}", self.url, self.status.as_u16()),
            p256dh: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4".to_owned(),
            auth: "BTBZMqHH6r4Tts7J_aSIgg".to_owned(),
        }
    }

    pub fn received(&self) -> usize {
        self.headers.lock().unwrap().len()
    }
}

pub fn push_client() -> PushClient {
    PushClient::new(
        reqwest::Client::new(),
        VAPID_PRIVATE,
        VAPID_PUBLIC,
        "https://contoh.test",
    )
    .unwrap()
}

#[derive(Clone, Default)]
pub struct FakeAi {
    replies: Arc<Mutex<VecDeque<String>>>,
    pub requests: Arc<Mutex<Vec<Value>>>,
}

impl FakeAi {
    pub async fn start(replies: &[&str]) -> (Self, AiClient) {
        let fake = Self {
            replies: Arc::new(Mutex::new(
                replies.iter().map(|reply| (*reply).to_owned()).collect(),
            )),
            requests: Arc::default(),
        };
        let app = Router::new()
            .route("/chat/completions", post(complete))
            .route("/user/balance", get(balance))
            .with_state(fake.clone());
        let url = serve(app).await;
        let client = AiClient::new(reqwest::Client::new(), &url, "kunci-tes".to_owned());
        (fake, client)
    }

    pub fn calls(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

pub async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{address}")
}

async fn balance(State(fake): State<FakeAi>) -> Json<Value> {
    fake.requests.lock().unwrap().push(json!("saldo"));
    Json(json!({
        "is_available": true,
        "balance_infos": [
            { "currency": "CNY", "total_balance": "110.00", "granted_balance": "10.00", "topped_up_balance": "100.00" },
            { "currency": "USD", "total_balance": "1.85", "granted_balance": "0.00", "topped_up_balance": "1.85" }
        ]
    }))
}

async fn complete(State(fake): State<FakeAi>, Json(body): Json<Value>) -> Json<Value> {
    fake.requests.lock().unwrap().push(body);
    let content = fake.replies.lock().unwrap().pop_front().unwrap_or_default();
    Json(json!({
        "choices": [{ "index": 0, "message": { "role": "assistant", "content": content }, "finish_reason": "stop" }],
        "usage": {
            "prompt_tokens": 1300, "completion_tokens": 150,
            "prompt_cache_hit_tokens": 800, "prompt_cache_miss_tokens": 500
        }
    }))
}
