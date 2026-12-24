use std::{io::Write, process::Stdio, time::Duration};

use thiserror::Error;
use tokio::{process::Command, time::timeout};

const SAMPLE_RATE: u32 = 16_000;
const BYTES_PER_SECOND: u32 = SAMPLE_RATE * 2;
const MAX_SECONDS: &str = "60";
const CONVERT_WITHIN: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("berkas sementara atau ffmpeg: {0}")]
    Io(#[from] std::io::Error),
    #[error("ffmpeg terlalu lama")]
    Slow,
    #[error("ffmpeg menolak rekaman: {0}")]
    Unreadable(String),
}

pub async fn to_wav(recording: &[u8]) -> Result<Vec<u8>, AudioError> {
    let mut source = tempfile::NamedTempFile::new()?;
    source.write_all(recording)?;
    let source = source.into_temp_path();
    let convert = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error"])
        .args(["-protocol_whitelist", "file,pipe"])
        .args(["-format_whitelist", "matroska,mov,ogg,wav"])
        .arg("-i")
        .arg(&source)
        .args(["-t", MAX_SECONDS, "-vn", "-ac", "1"])
        .args(["-ar", &SAMPLE_RATE.to_string(), "-f", "s16le", "pipe:1"])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = timeout(CONVERT_WITHIN, convert)
        .await
        .map_err(|_| AudioError::Slow)??;
    if !output.status.success() {
        let cause = String::from_utf8_lossy(&output.stderr);
        return Err(AudioError::Unreadable(cause.trim().to_owned()));
    }
    Ok(wav(&output.stdout))
}

fn wav(samples: &[u8]) -> Vec<u8> {
    let length = u32::try_from(samples.len()).unwrap_or(u32::MAX - 36);
    let mut file = Vec::with_capacity(44 + samples.len());
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + length).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    file.extend_from_slice(&BYTES_PER_SECOND.to_le_bytes());
    file.extend_from_slice(&2_u16.to_le_bytes());
    file.extend_from_slice(&16_u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&length.to_le_bytes());
    file.extend_from_slice(samples);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kepala_wav_sesuai_16_khz_mono() {
        let file = wav(&[1, 2, 3, 4]);
        assert_eq!(file.len(), 48);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(file[4..8], 40_u32.to_le_bytes());
        assert_eq!(file[24..28], 16_000_u32.to_le_bytes());
        assert_eq!(file[40..44], 4_u32.to_le_bytes());
        assert_eq!(file[44..], [1, 2, 3, 4]);
    }
}
