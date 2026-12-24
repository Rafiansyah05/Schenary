use aes_gcm::{
    Aes128Gcm, KeyInit,
    aead::{Aead, Nonce},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use hkdf::Hkdf;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use p256::{PublicKey, SecretKey, elliptic_curve::Generate, pkcs8::EncodePrivateKey};
use reqwest::{StatusCode, Url};
use serde::Serialize;
use sha2::Sha256;
use thiserror::Error;

use crate::config::ConfigError;

const HOSTS: [&str; 4] = [
    "fcm.googleapis.com",
    "push.services.mozilla.com",
    "push.apple.com",
    "notify.windows.com",
];
const TTL_SECONDS: &str = "600";
const TOKEN_HOURS: i64 = 12;
const RECORD_SIZE: u32 = 4096;
const LAST_RECORD: u8 = 2;

#[derive(Debug, Error)]
pub enum PushError {
    #[error("langganan sudah tidak berlaku")]
    Gone,
    #[error("kunci langganan rusak")]
    Key,
    #[error("layanan push membalas {0}")]
    Status(StatusCode),
    #[error("layanan push tidak terjangkau")]
    Network,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Subscription {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

impl Subscription {
    pub fn is_valid(&self) -> bool {
        let trusted = Url::parse(&self.endpoint).is_ok_and(|url| {
            url.scheme() == "https"
                && url.port().is_none()
                && url.host_str().is_some_and(|host| {
                    HOSTS.iter().any(|known| {
                        host.strip_suffix(known)
                            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
                    })
                })
        });
        trusted && self.endpoint.len() <= 2048 && self.keys().is_ok()
    }

    fn keys(&self) -> Result<(PublicKey, [u8; 16]), PushError> {
        let receiver =
            PublicKey::from_sec1_bytes(&decode(&self.p256dh)?).map_err(|_| PushError::Key)?;
        let secret = decode(&self.auth)?.try_into().map_err(|_| PushError::Key)?;
        Ok((receiver, secret))
    }
}

#[derive(Serialize)]
struct Claims<'a> {
    aud: String,
    exp: i64,
    sub: &'a str,
}

#[derive(Clone)]
pub struct PushClient {
    http: reqwest::Client,
    signer: EncodingKey,
    public_key: String,
    subject: String,
}

impl PushClient {
    pub fn new(
        http: reqwest::Client,
        private_key: &str,
        public_key: &str,
        origin: &str,
    ) -> Result<Self, ConfigError> {
        let secret = decode(private_key)
            .ok()
            .and_then(|bytes| SecretKey::from_slice(&bytes).ok())
            .ok_or(ConfigError::Invalid("VAPID_PRIVATE_KEY"))?;
        let public_key = public_key.trim_end_matches('=').to_owned();
        if URL_SAFE_NO_PAD.encode(secret.public_key().to_sec1_bytes()) != public_key {
            return Err(ConfigError::Invalid("VAPID_PUBLIC_KEY"));
        }
        let der = secret
            .to_pkcs8_der()
            .map_err(|_| ConfigError::Invalid("VAPID_PRIVATE_KEY"))?;
        let subject = if origin.starts_with("https://") {
            origin
        } else {
            "https://schenary.invalid"
        };
        Ok(Self {
            http,
            signer: EncodingKey::from_ec_der(der.as_bytes()),
            public_key,
            subject: subject.to_owned(),
        })
    }

    pub async fn send(&self, to: &Subscription, payload: &[u8]) -> Result<(), PushError> {
        let (receiver, secret) = to.keys()?;
        let mut salt = [0; 16];
        getrandom::fill(&mut salt).map_err(|_| PushError::Key)?;
        let body = encrypt(payload, &receiver, &secret, &SecretKey::generate(), &salt)?;
        let url = Url::parse(&to.endpoint).map_err(|_| PushError::Key)?;
        let claims = Claims {
            aud: url.origin().ascii_serialization(),
            exp: (Utc::now() + Duration::hours(TOKEN_HOURS)).timestamp(),
            sub: &self.subject,
        };
        let token = encode(&Header::new(Algorithm::ES256), &claims, &self.signer)
            .map_err(|_| PushError::Key)?;
        let response = self
            .http
            .post(url)
            .header("TTL", TTL_SECONDS)
            .header("Urgency", "high")
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .header(
                "Authorization",
                format!("vapid t={token}, k={}", self.public_key),
            )
            .body(body)
            .send()
            .await
            .map_err(|_| PushError::Network)?;
        match response.status() {
            status if status.is_success() => Ok(()),
            StatusCode::NOT_FOUND | StatusCode::GONE => Err(PushError::Gone),
            status => Err(PushError::Status(status)),
        }
    }
}

fn decode(value: &str) -> Result<Vec<u8>, PushError> {
    URL_SAFE_NO_PAD
        .decode(value.trim_end_matches('='))
        .map_err(|_| PushError::Key)
}

fn derive<const N: usize>(salt: &[u8], input: &[u8], info: &[u8]) -> Result<[u8; N], PushError> {
    let mut output = [0; N];
    Hkdf::<Sha256>::new(Some(salt), input)
        .expand(info, &mut output)
        .map_err(|_| PushError::Key)?;
    Ok(output)
}

fn encrypt(
    payload: &[u8],
    receiver: &PublicKey,
    secret: &[u8; 16],
    sender: &SecretKey,
    salt: &[u8; 16],
) -> Result<Vec<u8>, PushError> {
    let sender_public = sender.public_key().to_sec1_bytes();
    let shared = sender.diffie_hellman(receiver);
    let info = [
        b"WebPush: info\0".as_slice(),
        &receiver.to_sec1_bytes(),
        &sender_public,
    ]
    .concat();
    let input: [u8; 32] = derive(secret, shared.raw_secret_bytes(), &info)?;
    let key: [u8; 16] = derive(salt, &input, b"Content-Encoding: aes128gcm\0")?;
    let nonce: [u8; 12] = derive(salt, &input, b"Content-Encoding: nonce\0")?;
    let sealed = Aes128Gcm::new(&key.into())
        .encrypt(
            &Nonce::<Aes128Gcm>::from(nonce),
            [payload, &[LAST_RECORD]].concat().as_slice(),
        )
        .map_err(|_| PushError::Key)?;
    let key_length = u8::try_from(sender_public.len()).map_err(|_| PushError::Key)?;
    Ok([
        salt.as_slice(),
        &RECORD_SIZE.to_be_bytes(),
        &[key_length],
        &sender_public,
        &sealed,
    ]
    .concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECEIVER: &str =
        "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
    const SENDER: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
    const SENDER_PUBLIC: &str =
        "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";

    fn subscription(endpoint: &str) -> Subscription {
        Subscription {
            endpoint: endpoint.to_owned(),
            p256dh: RECEIVER.to_owned(),
            auth: "BTBZMqHH6r4Tts7J_aSIgg".to_owned(),
        }
    }

    #[test]
    fn hasil_enkripsi_sama_dengan_contoh_rfc_8291() {
        let (receiver, secret) = subscription("").keys().unwrap();
        let sender = SecretKey::from_slice(&decode(SENDER).unwrap()).unwrap();
        let salt = decode("DGv6ra1nlYgDCS1FRnbzlw")
            .unwrap()
            .try_into()
            .unwrap();
        let body = encrypt(
            b"When I grow up, I want to be a watermelon",
            &receiver,
            &secret,
            &sender,
            &salt,
        )
        .unwrap();
        assert_eq!(
            URL_SAFE_NO_PAD.encode(body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn hanya_layanan_push_resmi_yang_diterima() {
        for endpoint in [
            "https://fcm.googleapis.com/fcm/send/abc",
            "https://web.push.apple.com/abc",
            "https://sg2p.notify.windows.com/w/?token=abc",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
        ] {
            assert!(subscription(endpoint).is_valid(), "{endpoint}");
        }
        for endpoint in [
            "http://fcm.googleapis.com/fcm/send/abc",
            "https://127.0.0.1/abc",
            "https://jahatfcm.googleapis.com.contoh.test/abc",
            "https://jahatpush.apple.com/abc",
            "https://fcm.googleapis.com:8443/abc",
        ] {
            assert!(!subscription(endpoint).is_valid(), "{endpoint}");
        }
    }

    #[test]
    fn kunci_yang_tidak_sepasang_ditolak() {
        let client = |public| PushClient::new(reqwest::Client::new(), SENDER, public, "");
        assert!(client(SENDER_PUBLIC).is_ok());
        assert!(client(RECEIVER).is_err());
    }
}
