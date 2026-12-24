use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use axum::body::Bytes;
use serde::Deserialize;
use thiserror::Error;
use tokio::sync::Semaphore;

use crate::domain::settings::Voice;

const LISTEN_WITHIN: Duration = Duration::from_secs(30);
const SPEAK_WITHIN: Duration = Duration::from_secs(8);
const REMEMBERED: usize = 64;
const KEY_HEADER: &str = "Ocp-Apim-Subscription-Key";

#[derive(Debug, Error)]
pub enum SpeechError {
    #[error("koneksi: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Azure membalas {0}")]
    Status(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Recognition {
    recognition_status: String,
    #[serde(default)]
    display_text: String,
}

type Remembered = VecDeque<(String, Bytes)>;

#[derive(Clone)]
pub struct SpeechClient {
    http: reqwest::Client,
    listen_url: String,
    speak_url: String,
    key: String,
    turn: Arc<Semaphore>,
    spoken: Arc<Mutex<Remembered>>,
}

impl SpeechClient {
    pub fn new(http: reqwest::Client, base_url: Option<&str>, region: &str, key: String) -> Self {
        let host = |service: &str| {
            base_url.map_or_else(
                || format!("https://{region}.{service}.speech.microsoft.com"),
                str::to_owned,
            )
        };
        Self {
            http,
            listen_url: format!(
                "{}/speech/recognition/conversation/cognitiveservices/v1?language=id-ID&profanity=raw",
                host("stt")
            ),
            speak_url: format!("{}/cognitiveservices/v1", host("tts")),
            key,
            turn: Arc::new(Semaphore::new(1)),
            spoken: Arc::default(),
        }
    }

    pub async fn listen(&self, wav: Vec<u8>) -> Result<Option<String>, SpeechError> {
        let _turn = self.turn.acquire().await;
        let heard: Recognition = self
            .http
            .post(&self.listen_url)
            .timeout(LISTEN_WITHIN)
            .header(KEY_HEADER, &self.key)
            .header("Accept", "application/json")
            .header(
                "Content-Type",
                "audio/wav; codecs=audio/pcm; samplerate=16000",
            )
            .body(wav)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        match heard.recognition_status.as_str() {
            "Success" => {
                Ok(Some(heard.display_text.trim().to_owned()).filter(|text| !text.is_empty()))
            }
            "NoMatch" | "InitialSilenceTimeout" | "BabbleTimeout" => Ok(None),
            _ => Err(SpeechError::Status(heard.recognition_status)),
        }
    }

    pub async fn speak(&self, text: &str, name: &str, voice: Voice) -> Result<Bytes, SpeechError> {
        let ssml = ssml(text, name, voice);
        if let Some(audio) = self.recall(&ssml) {
            return Ok(audio);
        }
        let audio = self
            .http
            .post(&self.speak_url)
            .timeout(SPEAK_WITHIN)
            .header(KEY_HEADER, &self.key)
            .header("Content-Type", "application/ssml+xml")
            .header(
                "X-Microsoft-OutputFormat",
                "audio-24khz-48kbitrate-mono-mp3",
            )
            .header("User-Agent", "schenary-api")
            .body(ssml.clone())
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        self.remember(ssml, audio.clone());
        Ok(audio)
    }

    fn recall(&self, ssml: &str) -> Option<Bytes> {
        let spoken = self.spoken.lock().unwrap_or_else(PoisonError::into_inner);
        spoken
            .iter()
            .find(|(known, _)| known == ssml)
            .map(|(_, audio)| audio.clone())
    }

    fn remember(&self, ssml: String, audio: Bytes) {
        let mut spoken = self.spoken.lock().unwrap_or_else(PoisonError::into_inner);
        if spoken.len() == REMEMBERED {
            spoken.pop_front();
        }
        spoken.push_back((ssml, audio));
    }
}

fn ssml(text: &str, name: &str, Voice { rate, pitch }: Voice) -> String {
    format!(
        "<speak version='1.0' xml:lang='id-ID'><voice name='{}'>\
         <prosody rate='{rate:+}%' pitch='{pitch:+}%'>{}</prosody></voice></speak>",
        escape(name),
        escape(text)
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssml_memuat_setelan_dan_mengamankan_teks() {
        let voice = Voice {
            rate: 40,
            pitch: -5,
        };
        let ssml = ssml("R&D <besok>", "id-ID-GadisNeural", voice);
        assert!(ssml.contains("<voice name='id-ID-GadisNeural'>"));
        assert!(ssml.contains("rate='+40%' pitch='-5%'>R&amp;D &lt;besok&gt;<"));
    }
}
