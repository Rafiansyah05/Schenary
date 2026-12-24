use chrono::NaiveTime;
use serde::{Deserialize, Serialize};

use super::scheduler::{BusyWindow, WorkWindow};

const MAX_ROWS: usize = 70;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quiet {
    pub enabled: bool,
    pub start: NaiveTime,
    pub end: NaiveTime,
}

impl Default for Quiet {
    fn default() -> Self {
        Self {
            enabled: true,
            start: NaiveTime::from_hms_opt(23, 0, 0).unwrap_or_default(),
            end: NaiveTime::from_hms_opt(6, 0, 0).unwrap_or_default(),
        }
    }
}

pub const VOICE_NAME: &str = "id-ID-Gadis:DragonHDLatestNeural";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    pub rate: i16,
    pub pitch: i16,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            rate: -10,
            pitch: 0,
        }
    }
}

impl Voice {
    pub fn check(&self) -> Result<(), &'static str> {
        if (-50..=100).contains(&self.rate) && (-50..=50).contains(&self.pitch) {
            Ok(())
        } else {
            Err("Setelan suara tidak sah.")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub max_daily_min: i32,
    pub work_hours: Vec<WorkWindow>,
    pub busy_times: Vec<BusyWindow>,
    pub quiet: Quiet,
    #[serde(default)]
    pub voice: Voice,
}

impl Settings {
    pub fn check(&self) -> Result<(), &'static str> {
        if !(60..=600).contains(&self.max_daily_min) {
            return Err("Batas harian harus 1 sampai 10 jam.");
        }
        if self.work_hours.is_empty() {
            return Err("Pilih minimal satu hari kerja.");
        }
        if self.work_hours.len() > MAX_ROWS || self.busy_times.len() > MAX_ROWS {
            return Err("Terlalu banyak rentang waktu.");
        }
        let hours = self
            .work_hours
            .iter()
            .map(|window| (window.weekday, window.start_time, window.end_time));
        let busy = self
            .busy_times
            .iter()
            .map(|window| (window.weekday, window.start_time, window.end_time));
        for (weekday, start, end) in hours.clone().chain(busy) {
            if !(1..=7).contains(&weekday) {
                return Err("Hari tidak sah.");
            }
            if end <= start {
                return Err("Jam selesai harus setelah jam mulai.");
            }
        }
        let mut sorted: Vec<_> = hours.collect();
        sorted.sort_unstable();
        if sorted
            .windows(2)
            .any(|pair| pair[0].0 == pair[1].0 && pair[1].1 < pair[0].2)
        {
            return Err("Ada jam kerja yang bertumpuk.");
        }
        if self
            .busy_times
            .iter()
            .any(|window| !(1..=60).contains(&window.label.trim().chars().count()))
        {
            return Err("Nama jam sibuk harus 1 sampai 60 huruf.");
        }
        if self.quiet.enabled && self.quiet.start == self.quiet.end {
            return Err("Jam mulai dan selesai tenang tidak boleh sama.");
        }
        self.voice.check()
    }

    pub fn same_hours(&self, other: &Self) -> bool {
        self.max_daily_min == other.max_daily_min
            && self.work_hours == other.work_hours
            && self.busy_times == other.busy_times
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(work: &[(i16, &str, &str)]) -> Settings {
        Settings {
            max_daily_min: 300,
            work_hours: work
                .iter()
                .map(|(weekday, start, end)| WorkWindow {
                    weekday: *weekday,
                    start_time: start.parse().unwrap(),
                    end_time: end.parse().unwrap(),
                })
                .collect(),
            busy_times: Vec::new(),
            quiet: Quiet::default(),
            voice: Voice::default(),
        }
    }

    #[test]
    fn jam_dari_browser_tanpa_detik_terbaca() {
        let body = r#"{"max_daily_min":300,"busy_times":[],
            "quiet":{"enabled":true,"start":"23:00","end":"06:00"},
            "work_hours":[{"weekday":1,"start_time":"09:00","end_time":"12:00"}]}"#;
        let parsed: Settings = serde_json::from_str(body).unwrap();
        assert_eq!(parsed, settings(&[(1, "09:00", "12:00")]));
        assert!(parsed.check().is_ok());
    }

    #[test]
    fn rentang_bertumpuk_ditolak_tapi_bersambung_boleh() {
        assert!(
            settings(&[(1, "13:00", "15:00"), (1, "09:00", "13:30")])
                .check()
                .is_err()
        );
        assert!(
            settings(&[(1, "13:00", "15:00"), (1, "09:00", "13:00")])
                .check()
                .is_ok()
        );
        assert!(
            settings(&[(1, "09:00", "12:00"), (2, "09:00", "12:00")])
                .check()
                .is_ok()
        );
    }

    #[test]
    fn isian_tidak_wajar_ditolak() {
        assert!(settings(&[]).check().is_err());
        assert!(settings(&[(8, "09:00", "12:00")]).check().is_err());
        assert!(settings(&[(1, "12:00", "12:00")]).check().is_err());
        let mut long = settings(&[(1, "09:00", "12:00")]);
        long.max_daily_min = 601;
        assert!(long.check().is_err());
        let mut shrill = settings(&[(1, "09:00", "12:00")]);
        shrill.voice.pitch = 51;
        assert!(shrill.check().is_err());
    }
}
