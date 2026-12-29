use std::{
    process::Command,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    body::{Body, Bytes, to_bytes},
    http::{HeaderMap, Request, StatusCode},
    response::Response,
    routing::post,
};
use schenary_api::{audio::to_wav, db, domain::settings::Voice, speech::SpeechClient};
use serde_json::{Value, json};

use crate::{auth::Setup, database::begin, plan::wib, support::serve};

#[derive(Clone, Default)]
struct FakeSpeech {
    heard: Arc<Mutex<Vec<(HeaderMap, Bytes)>>>,
    said: Arc<Mutex<Vec<String>>>,
}

impl FakeSpeech {
    async fn start(recognition: Value) -> (Self, String) {
        let fake = Self::default();
        let (heard, said) = (fake.heard.clone(), fake.said.clone());
        let app = Router::new()
            .route(
                "/speech/recognition/conversation/cognitiveservices/v1",
                post(move |headers: HeaderMap, body: Bytes| async move {
                    heard.lock().unwrap().push((headers, body));
                    Json(recognition)
                }),
            )
            .route(
                "/cognitiveservices/v1",
                post(move |body: String| async move {
                    said.lock().unwrap().push(body);
                    "mp3"
                }),
            );
        (fake, serve(app).await)
    }
}

fn client(url: &str) -> SpeechClient {
    SpeechClient::new(
        reqwest::Client::new(),
        Some(url),
        "eastasia",
        "kunci".to_owned(),
    )
}

fn record(extension: &str, codec: &str) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(format!("rekaman.{extension}"));
    let status = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-f", "lavfi"])
        .args(["-i", "sine=frequency=300:duration=1", "-c:a", codec])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::read(path).unwrap()
}

async fn send(setup: &Setup, recording: &[u8]) -> Response {
    let mut body =
        b"--batas\r\ncontent-disposition: form-data; name=\"audio\"; filename=\"vn\"\r\n\r\n"
            .to_vec();
    body.extend_from_slice(recording);
    body.extend_from_slice(b"\r\n--batas--\r\n");
    let request = Request::post("/v1/messages/voice")
        .header("content-type", "multipart/form-data; boundary=batas");
    setup.as_owner(request, Body::from(body)).await
}

async fn read(response: Response) -> Value {
    serde_json::from_slice(&to_bytes(response.into_body(), 10_000).await.unwrap()).unwrap()
}

#[tokio::test]
async fn rekaman_chrome_dan_iphone_menjadi_wav() {
    for (extension, codec) in [("webm", "libopus"), ("mp4", "aac")] {
        let file = to_wav(&record(extension, codec)).await.unwrap();
        assert_eq!(&file[..4], b"RIFF", "{extension}");
        let seconds = (file.len() - 44) as f64 / 32_000.0;
        assert!((0.9..1.2).contains(&seconds), "{extension}: {seconds}");
    }
    assert!(to_wav(b"bukan rekaman").await.is_err());
}

#[tokio::test]
async fn permintaan_azure_sesuai_dan_status_diterjemahkan() {
    let (fake, url) = FakeSpeech::start(
        json!({ "RecognitionStatus": "Success", "DisplayText": "Besok rapat.", "Offset": 1, "Duration": 2 }),
    )
    .await;
    let heard = client(&url).listen(vec![0; 50]).await.unwrap();
    assert_eq!(heard.as_deref(), Some("Besok rapat."));
    let (headers, _) = fake.heard.lock().unwrap().remove(0);
    assert_eq!(headers["ocp-apim-subscription-key"], "kunci");
    assert_eq!(
        headers["content-type"],
        "audio/wav; codecs=audio/pcm; samplerate=16000"
    );

    for silent in ["NoMatch", "InitialSilenceTimeout", "BabbleTimeout"] {
        let (_, url) = FakeSpeech::start(json!({ "RecognitionStatus": silent })).await;
        assert!(client(&url).listen(Vec::new()).await.unwrap().is_none());
    }
    let (_, url) = FakeSpeech::start(json!({ "RecognitionStatus": "Error" })).await;
    assert!(client(&url).listen(Vec::new()).await.is_err());
}

#[tokio::test]
async fn kalimat_yang_sama_hanya_disuarakan_sekali() {
    let (fake, url) = FakeSpeech::start(Value::Null).await;
    let speech = client(&url);
    let voice = Voice::default();
    for text in ["Rapat dicatat.", "Rapat dicatat.", "Lain."] {
        let audio = speech.speak(text, "id-ID-GadisNeural", voice).await;
        assert_eq!(audio.unwrap(), "mp3");
    }
    assert_eq!(fake.said.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn vn_tanpa_suara_diminta_ulang_tanpa_ai() {
    let (_, url) = FakeSpeech::start(json!({ "RecognitionStatus": "NoMatch" })).await;
    let setup = Setup::with_speech(&url).await;
    let response = send(&setup, &record("webm", "libopus")).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = read(response).await;
    assert_eq!(body["heard"], Value::Null);
    assert_eq!(
        body["reply"],
        "Suaramu belum kedengeran jelas. Rekam lagi, ya."
    );
}

#[tokio::test]
async fn gagal_setelah_terdengar_mengembalikan_teksnya() {
    let (_, url) =
        FakeSpeech::start(json!({ "RecognitionStatus": "Success", "DisplayText": "Besok rapat." }))
            .await;
    let setup = Setup::with_speech(&url).await;
    let body = read(send(&setup, &record("webm", "libopus")).await).await;
    assert_eq!(body["heard"], "Besok rapat.");
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn rekaman_rusak_dan_terlalu_besar_ditolak() {
    let (fake, url) = FakeSpeech::start(Value::Null).await;
    let setup = Setup::with_speech(&url).await;
    for recording in [b"bukan rekaman".to_vec(), vec![0; 4 * 1024 * 1024]] {
        let response = send(&setup, &recording).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert!(fake.heard.lock().unwrap().is_empty());
}

#[tokio::test]
#[ignore = "butuh DATABASE_URL"]
async fn setelan_suara_tersimpan() {
    let (mut tx, owner) = begin().await;
    let (name, voice) = db::settings::voice(&mut tx, owner).await.unwrap();
    assert_eq!(
        (name.as_str(), voice),
        ("id-ID-Gadis:DragonHDLatestNeural", Voice::default())
    );
    let mut settings = crate::plan::hours(300);
    settings.voice = Voice {
        rate: 10,
        pitch: -5,
    };
    db::settings::save(&mut tx, owner, &settings, wib(chrono::Utc::now()))
        .await
        .unwrap();
    let (_, saved) = db::settings::load(&mut tx, owner).await.unwrap();
    assert_eq!(saved.voice, settings.voice);
    let (_, voice) = db::settings::voice(&mut tx, owner).await.unwrap();
    assert_eq!(voice, settings.voice);
}
