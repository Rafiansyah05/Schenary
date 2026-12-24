use std::time::{Duration, Instant};

use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{
    Algorithm, DecodingKey, Validation, decode, decode_header,
    jwk::{Jwk, JwkSet},
};
use serde::Deserialize;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

const REFRESH_AFTER: Duration = Duration::from_secs(600);
const RETRY_AFTER: Duration = Duration::from_secs(30);

#[derive(Deserialize)]
struct Claims {
    sub: Uuid,
}

struct KeyCache {
    keys: JwkSet,
    fetched_at: Option<Instant>,
}

pub struct JwtVerifier {
    http: reqwest::Client,
    jwks_url: String,
    validation: Validation,
    owner: Uuid,
    cache: RwLock<KeyCache>,
}

impl JwtVerifier {
    pub fn new(http: reqwest::Client, supabase_url: &str, owner: Uuid) -> Self {
        let issuer = format!("{supabase_url}/auth/v1");
        let mut validation = Validation::new(Algorithm::ES256);
        validation.set_audience(&["authenticated"]);
        validation.set_issuer(&[&issuer]);
        validation.set_required_spec_claims(&["exp", "aud", "iss", "sub"]);
        Self {
            http,
            jwks_url: format!("{issuer}/.well-known/jwks.json"),
            validation,
            owner,
            cache: RwLock::new(KeyCache {
                keys: JwkSet { keys: Vec::new() },
                fetched_at: None,
            }),
        }
    }

    pub async fn verify(&self, token: &str) -> Result<Uuid, AppError> {
        let header = decode_header(token).map_err(|_| AppError::Unauthorized)?;
        if header.alg != Algorithm::ES256 {
            return Err(AppError::Unauthorized);
        }
        let kid = header.kid.ok_or(AppError::Unauthorized)?;
        let jwk = self.find_key(&kid).await.ok_or(AppError::Unauthorized)?;
        let key = DecodingKey::from_jwk(&jwk).map_err(|_| AppError::Unauthorized)?;
        let claims = decode::<Claims>(token, &key, &self.validation)
            .map_err(|_| AppError::Unauthorized)?
            .claims;
        if claims.sub == self.owner {
            Ok(claims.sub)
        } else {
            Err(AppError::Unauthorized)
        }
    }

    async fn find_key(&self, kid: &str) -> Option<Jwk> {
        {
            let cache = self.cache.read().await;
            let known = cache.keys.find(kid).cloned();
            let limit = if known.is_some() {
                REFRESH_AFTER
            } else {
                RETRY_AFTER
            };
            if cache.fetched_at.is_some_and(|at| at.elapsed() < limit) {
                return known;
            }
        }
        let fetched = self.fetch_keys().await;
        let mut cache = self.cache.write().await;
        match fetched {
            Ok(keys) => {
                cache.keys = keys;
                cache.fetched_at = Some(Instant::now());
            }
            Err(cause) => tracing::warn!(%cause, "JWKS gagal diambil"),
        }
        cache.keys.find(kid).cloned()
    }

    async fn fetch_keys(&self) -> Result<JwkSet, reqwest::Error> {
        self.http
            .get(&self.jwks_url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
}

pub async fn require_owner(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(AppError::Unauthorized)?;
    state.verifier.verify(token).await?;
    Ok(next.run(request).await)
}
