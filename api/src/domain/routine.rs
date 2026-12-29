use chrono::{DateTime, Datelike, Days, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    model::{valid_priority, valid_title},
    time::{Local, day_end, day_in, instant},
};

pub const DAYS_AHEAD: u64 = 6;
const MONTH_AHEAD: u64 = 31;
pub const DEFAULT_MINUTES: i32 = 60;
pub const DEFAULT_PRIORITY: i16 = 2;
const MAX_MINUTES: i32 = 720;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow)]
pub struct Routine {
    pub id: Uuid,
    pub title: String,
    pub weekdays: Vec<i16>,
    pub month_day: Option<i16>,
    pub start_time: NaiveTime,
    pub duration_min: i32,
    pub priority: i16,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutineInput {
    pub title: String,
    pub weekdays: Vec<i16>,
    pub month_day: Option<i16>,
    pub start_time: NaiveTime,
    pub duration_min: i32,
    pub priority: i16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoutinePatch {
    pub title: Option<String>,
    pub weekdays: Option<Vec<i16>>,
    pub month_day: Option<i16>,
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
        if self.month_day.is_some() {
            self.weekdays.clear();
        }
        self.weekdays.sort_unstable();
        self.weekdays.dedup();
        if !valid_title(&self.title) {
            return Err("Judul harus 1 sampai 200 huruf.");
        }
        match self.month_day {
            Some(day) if !(1..=31).contains(&day) => return Err("Tanggal harus 1 sampai 31."),
            None if self.weekdays.is_empty() => return Err("Pilih minimal satu hari."),
            _ => {}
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
        let weekdays = self.weekdays.filter(|weekdays| !weekdays.is_empty());
        let month_day = match weekdays {
            Some(_) => self.month_day,
            None => self.month_day.or(routine.month_day),
        };
        RoutineInput {
            title: self.title.unwrap_or_else(|| routine.title.clone()),
            weekdays: weekdays.unwrap_or_else(|| routine.weekdays.clone()),
            month_day,
            start_time: self.start_time.unwrap_or(routine.start_time),
            duration_min: self.duration_min.unwrap_or(routine.duration_min),
            priority: self.priority.unwrap_or(routine.priority),
        }
    }
}

impl Routine {
    pub fn coming(&self, now: Local) -> Vec<Occurrence> {
        let today = now.date_naive();
        let ahead = self.month_day.map_or(DAYS_AHEAD, |_| MONTH_AHEAD);
        (0..=ahead)
            .filter_map(|ahead| today.checked_add_days(Days::new(ahead)))
            .filter(|day| self.falls_on(*day))
            .map(|day| {
                let starts_at = instant(day, self.start_time, now.timezone());
                Occurrence {
                    day,
                    starts_at,
                    due_at: due_at(starts_at, self.duration_min, now.timezone()),
                }
            })
            .filter(|occurrence| occurrence.starts_at > now)
            .collect()
    }

    fn falls_on(&self, day: NaiveDate) -> bool {
        match self.month_day {
            Some(month_day) => {
                let last = i64::from(day.num_days_in_month());
                i64::from(day.day()) == i64::from(month_day).min(last)
            }
            None => self.weekdays.iter().any(|weekday| {
                i64::from(*weekday) == i64::from(day.weekday().number_from_monday())
            }),
        }
    }
}

pub fn due_at(starts_at: DateTime<Utc>, minutes: i32, zone: Tz) -> DateTime<Utc> {
    day_end(day_in(starts_at, zone), zone).max(starts_at + Duration::minutes(i64::from(minutes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::time::wib;

    fn at(value: &str) -> DateTime<Utc> {
        format!("2026-12-{value}:00+07:00").parse().unwrap()
    }

    fn routine(weekdays: &[i16], start_time: &str, duration_min: i32) -> Routine {
        Routine {
            id: Uuid::nil(),
            title: "Olahraga".to_owned(),
            weekdays: weekdays.to_vec(),
            month_day: None,
            start_time: start_time.parse().unwrap(),
            duration_min,
            priority: 2,
        }
    }

    #[test]
    fn hanya_hari_terpilih_yang_belum_lewat() {
        let days = |weekdays: &[i16], now: &str| -> Vec<u32> {
            routine(weekdays, "06:00", 30)
                .coming(wib(at(now)))
                .iter()
                .map(|occurrence| occurrence.day.day())
                .collect()
        };
        assert_eq!(days(&[1, 3, 5], "23T05:00"), [23, 25, 28]);
        assert_eq!(days(&[1, 3, 5], "23T07:00"), [25, 28]);
        assert_eq!(days(&[1, 2, 3, 4, 5, 6, 7], "23T05:00").len(), 7);
    }

    #[test]
    fn bulanan_selalu_punya_tanggal_berikutnya() {
        let next = |month_day: i16, now: &str| -> Vec<String> {
            let monthly = Routine {
                month_day: Some(month_day),
                ..routine(&[], "09:00", 60)
            };
            monthly
                .coming(wib(now.parse().unwrap()))
                .iter()
                .map(|occurrence| occurrence.day.to_string())
                .collect()
        };
        assert_eq!(next(25, "2026-12-26T05:00:00Z"), ["2027-01-25"]);
        assert_eq!(next(25, "2026-12-25T05:00:00Z"), ["2027-01-25"]);
        assert_eq!(
            next(25, "2026-12-25T01:00:00Z"),
            ["2026-12-25", "2027-01-25"]
        );
        assert_eq!(next(31, "2027-02-10T05:00:00Z"), ["2027-02-28"]);
        assert_eq!(next(31, "2027-01-31T05:00:00Z"), ["2027-02-28"]);
    }

    #[test]
    fn mingguan_dan_bulanan_bisa_ditukar() {
        let weekly = routine(&[1, 3], "06:00", 30);
        let patch = RoutinePatch {
            month_day: Some(25),
            ..RoutinePatch::default()
        };
        let monthly = patch.onto(&weekly).checked().unwrap();
        assert_eq!((monthly.weekdays, monthly.month_day), (vec![], Some(25)));

        let saved = Routine {
            month_day: Some(25),
            ..routine(&[], "06:00", 30)
        };
        let patch = RoutinePatch {
            weekdays: Some(vec![2]),
            ..RoutinePatch::default()
        };
        let back = patch.onto(&saved);
        assert_eq!((back.weekdays, back.month_day), (vec![2], None));
        assert_eq!(RoutinePatch::default().onto(&saved).month_day, Some(25));
    }

    #[test]
    fn batasnya_akhir_hari_kecuali_melewati_tengah_malam() {
        let due = |start: &str| routine(&[3], start, 60).coming(wib(at("23T05:00")))[0].due_at;
        assert_eq!(due("06:00"), at("23T23:59"));
        assert_eq!(due("23:30"), at("24T00:30"));
    }

    #[test]
    fn jamnya_mengikuti_zona_setempat() {
        let now = at("23T05:00").with_timezone(&Tz::Asia__Makassar);
        let next = &routine(&[4], "06:00", 60).coming(now)[0];
        assert_eq!(next.starts_at, at("24T05:00"));
        assert_eq!(next.due_at, at("24T22:59"));
    }

    #[test]
    fn isian_dirapikan_dan_diperiksa() {
        let input = |weekdays: &[i16], minutes: i32| RoutineInput {
            title: " Olahraga ".to_owned(),
            weekdays: weekdays.to_vec(),
            month_day: None,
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
        for month_day in [0, 32] {
            let monthly = RoutineInput {
                month_day: Some(month_day),
                ..input(&[], 30)
            };
            assert!(monthly.checked().is_err());
        }
    }
}
