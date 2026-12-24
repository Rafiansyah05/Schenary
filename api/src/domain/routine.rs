use chrono::{DateTime, Datelike, Days, Duration, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    model::{valid_priority, valid_title},
    time::{from_wib, wib},
};

pub const DAYS_AHEAD: u64 = 6;
pub const DEFAULT_MINUTES: i32 = 60;
pub const DEFAULT_PRIORITY: i16 = 2;
const MAX_MINUTES: i32 = 720;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow)]
pub struct Routine {
    pub id: Uuid,
    pub title: String,
    pub weekdays: Vec<i16>,
    pub start_time: NaiveTime,
    pub duration_min: i32,
    pub priority: i16,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutineInput {
    pub title: String,
    pub weekdays: Vec<i16>,
    pub start_time: NaiveTime,
    pub duration_min: i32,
    pub priority: i16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoutinePatch {
    pub title: Option<String>,
    pub weekdays: Option<Vec<i16>>,
    pub start_time: Option<NaiveTime>,
    pub duration_min: Option<i32>,
    pub priority: Option<i16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    pub day: NaiveDate,
    pub starts_at: DateTime<Utc>,
    pub due_at: DateTime<Utc>,
}

impl RoutineInput {
    pub fn checked(mut self) -> Result<Self, &'static str> {
        self.title = self.title.trim().to_owned();
        self.weekdays.sort_unstable();
        self.weekdays.dedup();
        if !valid_title(&self.title) {
            return Err("Judul harus 1 sampai 200 huruf.");
        }
        if self.weekdays.is_empty() {
            return Err("Pilih minimal satu hari.");
        }
        if !self.weekdays.iter().all(|day| (1..=7).contains(day)) {
            return Err("Hari tidak sah.");
        }
        if !(1..=MAX_MINUTES).contains(&self.duration_min) {
            return Err("Durasi harus 1 sampai 720 menit.");
        }
        if !valid_priority(self.priority) {
            return Err("Prioritas tidak sah.");
        }
        Ok(self)
    }
}

impl RoutinePatch {
    pub fn onto(self, routine: &Routine) -> RoutineInput {
        RoutineInput {
            title: self.title.unwrap_or_else(|| routine.title.clone()),
            weekdays: self.weekdays.unwrap_or_else(|| routine.weekdays.clone()),
            start_time: self.start_time.unwrap_or(routine.start_time),
            duration_min: self.duration_min.unwrap_or(routine.duration_min),
            priority: self.priority.unwrap_or(routine.priority),
        }
    }
}

impl Routine {
    pub fn coming(&self, now: DateTime<Utc>) -> Vec<Occurrence> {
        let today = wib(now).date_naive();
        (0..=DAYS_AHEAD)
            .filter_map(|ahead| today.checked_add_days(Days::new(ahead)))
            .filter(|day| {
                self.weekdays.iter().any(|weekday| {
                    i64::from(*weekday) == i64::from(day.weekday().number_from_monday())
                })
            })
            .map(|day| {
                let starts_at = from_wib(day, self.start_time);
                Occurrence {
                    day,
                    starts_at,
                    due_at: due_at(starts_at, self.duration_min),
                }
            })
            .filter(|occurrence| occurrence.starts_at > now)
            .collect()
    }
}

pub fn due_at(starts_at: DateTime<Utc>, minutes: i32) -> DateTime<Utc> {
    let day_end = from_wib(wib(starts_at).date_naive(), NaiveTime::MIN) + Duration::minutes(1439);
    day_end.max(starts_at + Duration::minutes(i64::from(minutes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: &str) -> DateTime<Utc> {
        format!("2026-12-{value}:00+07:00").parse().unwrap()
    }

    fn routine(weekdays: &[i16], start_time: &str, duration_min: i32) -> Routine {
        Routine {
            id: Uuid::nil(),
            title: "Olahraga".to_owned(),
            weekdays: weekdays.to_vec(),
            start_time: start_time.parse().unwrap(),
            duration_min,
            priority: 2,
        }
    }

    #[test]
    fn hanya_hari_terpilih_yang_belum_lewat() {
        let days = |weekdays: &[i16], now: &str| -> Vec<u32> {
            routine(weekdays, "06:00", 30)
                .coming(at(now))
                .iter()
                .map(|occurrence| occurrence.day.day())
                .collect()
        };
        assert_eq!(days(&[1, 3, 5], "23T05:00"), [23, 25, 28]);
        assert_eq!(days(&[1, 3, 5], "23T07:00"), [25, 28]);
        assert_eq!(days(&[1, 2, 3, 4, 5, 6, 7], "23T05:00").len(), 7);
    }

    #[test]
    fn batasnya_akhir_hari_kecuali_melewati_tengah_malam() {
        let due = |start: &str| routine(&[3], start, 60).coming(at("23T05:00"))[0].due_at;
        assert_eq!(due("06:00"), at("23T23:59"));
        assert_eq!(due("23:30"), at("24T00:30"));
    }

    #[test]
    fn isian_dirapikan_dan_diperiksa() {
        let input = |weekdays: &[i16], minutes: i32| RoutineInput {
            title: " Olahraga ".to_owned(),
            weekdays: weekdays.to_vec(),
            start_time: NaiveTime::MIN,
            duration_min: minutes,
            priority: 2,
        };
        let checked = input(&[5, 1, 5], 30).checked().unwrap();
        assert_eq!(checked.title, "Olahraga");
        assert_eq!(checked.weekdays, [1, 5]);
        assert!(input(&[], 30).checked().is_err());
        assert!(input(&[8], 30).checked().is_err());
        assert!(input(&[1], 721).checked().is_err());
    }
}
