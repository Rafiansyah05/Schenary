use axum::{
    Json, Router,
    body::Body,
    http::{Request, StatusCode, request::Builder},
    response::Response,
    routing::get,
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, jwk::Jwk};
use p256::{
    SecretKey,
    elliptic_curve::Generate,
    pkcs8::{EncodePrivateKey, LineEnding},
};
use schenary_api::{config::Config, routes, state::AppState};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

const OWNER: Uuid = Uuid::from_u128(7);

fn new_key() -> EncodingKey {
    let pem = SecretKey::generate().to_pkcs8_pem(LineEnding::LF).unwrap();
    EncodingKey::from_ec_pem(pem.as_bytes()).unwrap()
}

pub struct Setup {
    app: Router,
    key: EncodingKey,
    issuer: String,
}

impl Setup {
    async fn new() -> Self {
        Self::with_speech("http://127.0.0.1:1").await
    }

    pub async fn with_speech(speech_url: &str) -> Self {
        let key = new_key();
        let mut jwk =
            serde_json::to_value(Jwk::from_encoding_key(&key, Algorithm::ES256).unwrap()).unwrap();
        jwk["kid"] = json!("k1");
        let jwks = json!({ "keys": [jwk] });
        let server = Router::new().route(
            "/auth/v1/.well-known/jwks.json",
            get(move || std::future::ready(Json(jwks.clone()))),
        );
        let url = crate::support::serve(server).await;
        let state = AppState::new(Config {
            database_url: "postgres://tes:tes@127.0.0.1:1/tes".to_owned(),
            supabase_url: url.clone(),
            owner_user_id: OWNER,
            deepseek_api_key: "tes".to_owned(),
            deepseek_base_url: "http://127.0.0.1:1".to_owned(),
            azure_speech_key: "tes".to_owned(),
            azure_speech_region: "eastasia".to_owned(),
            azure_speech_base_url: Some(speech_url.to_owned()),
            vapid_private_key: crate::support::VAPID_PRIVATE.to_owned(),
            vapid_public_key: crate::support::VAPID_PUBLIC.to_owned(),
            allowed_origin: "http://localhost:3000".to_owned(),
            bind_addr: String::new(),
        })
        .unwrap();
        Self {
            app: routes::router(state).unwrap(),
            key,
            issuer: format!("{url}/auth/v1"),
        }
    }

    fn claims(&self) -> Value {
        json!({
            "sub": OWNER, "aud": "authenticated", "iss": self.issuer,
            "exp": chrono::Utc::now().timestamp() + 3600
        })
    }

    async fn status(&self, claims: &Value, key: &EncodingKey) -> StatusCode {
        self.send(Some(&token(claims, key))).await
    }

    pub async fn as_owner(&self, request: Builder, body: Body) -> Response {
        let token = token(&self.claims(), &self.key);
        let request = request.header("authorization", format!("Bearer {token}"));
        self.app
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap()
    }

    async fn send(&self, token: Option<&str>) -> StatusCode {
        let mut request =
            Request::post("/v1/messages/text").header("content-type", "application/json");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = request.body(Body::from(r#"{"text":" "}"#)).unwrap();
        self.app.clone().oneshot(request).await.unwrap().status()
    }
}

fn token(claims: &Value, key: &EncodingKey) -> String {
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some("k1".to_owned());
    encode(&header, claims, key).unwrap()
}

#[tokio::test]
async fn pemilik_diterima() {
    let setup = Setup::new().await;
    let status = setup.status(&setup.claims(), &setup.key).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn tanpa_token_atau_token_rusak_ditolak() {
    let setup = Setup::new().await;
    assert_eq!(setup.send(None).await, StatusCode::UNAUTHORIZED);
    assert_eq!(setup.send(Some("abc")).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn akun_lain_kedaluwarsa_dan_kunci_palsu_ditolak() {
    let setup = Setup::new().await;
    for (field, value) in [
        ("sub", json!(Uuid::from_u128(8))),
        ("exp", json!(chrono::Utc::now().timestamp() - 3600)),
        ("aud", json!("anon")),
        ("iss", json!("https://lain.example/auth/v1")),
    ] {
        let mut claims = setup.claims();
        claims[field] = value;
        assert_eq!(
            setup.status(&claims, &setup.key).await,
            StatusCode::UNAUTHORIZED,
            "{field}"
        );
    }
    let forged = setup.status(&setup.claims(), &new_key()).await;
    assert_eq!(forged, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn semua_endpoint_butuh_login() {
    let setup = Setup::new().await;
    let id = Uuid::nil();
    for (method, path) in [
        ("GET", "/v1/tasks?status=active".to_owned()),
        ("PATCH", format!("/v1/tasks/{id}")),
        ("DELETE", format!("/v1/tasks/{id}")),
        ("POST", "/v1/messages/text".to_owned()),
        ("POST", "/v1/messages/voice".to_owned()),
        ("POST", "/v1/tts".to_owned()),
        ("POST", format!("/v1/tasks/{id}/schedule")),
        ("GET", "/v1/today".to_owned()),
        (
            "GET",
            "/v1/schedule?from=2026-12-21&to=2026-12-27".to_owned(),
        ),
        ("POST", format!("/v1/blocks/{id}/done")),
        ("GET", "/v1/settings".to_owned()),
        ("GET", "/v1/usage".to_owned()),
        ("GET", "/v1/events".to_owned()),
        ("POST", "/v1/push/subscriptions".to_owned()),
        ("DELETE", "/v1/push/subscriptions".to_owned()),
        ("PUT", "/v1/settings".to_owned()),
    ] {
        let request = Request::builder()
            .method(method)
            .uri(&path)
            .body(Body::empty())
            .unwrap();
        let status = setup.app.clone().oneshot(request).await.unwrap().status();
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}
