use chrono::{DateTime, Datelike, Days, Duration, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

pub type Local = DateTime<Tz>;

pub const DEFAULT_ZONE: Tz = Tz::Asia__Jakarta;
const FAR_DAYS: i64 = 300;

const DAYS: [&str; 7] = [
    "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
];
pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];
pub const MONTHS_IN_FULL: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

pub fn day_in(at: DateTime<Utc>, zone: Tz) -> NaiveDate {
    at.with_timezone(&zone).date_naive()
}

pub fn instant(day: NaiveDate, time: NaiveTime, zone: Tz) -> DateTime<Utc> {
    let wanted = day.and_time(time);
    zone.from_local_datetime(&wanted)
        .earliest()
        .or_else(|| {
            zone.from_local_datetime(&(wanted + Duration::hours(1)))
                .earliest()
        })
        .map_or_else(|| wanted.and_utc(), |at| at.to_utc())
}

pub fn day_end(day: NaiveDate, zone: Tz) -> DateTime<Utc> {
    let last_minute = NaiveTime::from_hms_opt(23, 59, 0).unwrap_or_default();
    instant(day, last_minute, zone)
}

pub fn clock(at: DateTime<Utc>, now: Local) -> String {
    hour(at.with_timezone(&now.timezone()).time())
}

pub fn hour(time: NaiveTime) -> String {
    format!("{:02}.{:02}", time.hour(), time.minute())
}

pub fn range(starts_at: DateTime<Utc>, ends_at: DateTime<Utc>, now: Local) -> String {
    format!("{} sampai {}", moment(starts_at, now), clock(ends_at, now))
}

pub fn day_start(now: Local) -> DateTime<Utc> {
    instant(now.date_naive(), NaiveTime::MIN, now.timezone())
}

pub fn month_start(now: Local) -> DateTime<Utc> {
    let day = now.date_naive();
    let first = day - Days::new(u64::from(day.day0()));
    instant(first, NaiveTime::MIN, now.timezone())
}

pub fn day_name(date: &impl Datelike) -> &'static str {
    DAYS[date.weekday().num_days_from_monday() as usize]
}

pub fn moment(at: DateTime<Utc>, now: Local) -> String {
    let day = day_in(at, now.timezone());
    format!("{} {}", near_day(day, now), clock(at, now))
}

pub fn near_day(day: NaiveDate, now: Local) -> String {
    match (day - now.date_naive()).num_days() {
        0 => "hari ini".to_owned(),
        1 => "besok".to_owned(),
        _ => date(day, now),
    }
}

pub fn date(day: NaiveDate, now: Local) -> String {
    let month = MONTHS[day.month0() as usize];
    let text = format!("{}, {} {month}", day_name(&day), day.day());
    if (day - now.date_naive()).num_days().abs() > FAR_DAYS {
        format!("{text} {}", day.year())
    } else {
        text
    }
}

pub fn weekday_name(weekday: i16) -> &'static str {
    usize::try_from(weekday - 1)
        .ok()
        .and_then(|index| DAYS.get(index))
        .copied()
        .unwrap_or_default()
}

pub fn calendar(now: Local) -> Vec<String> {
    let today = now.date_naive();
    (0..8)
        .filter_map(|offset| today.checked_add_days(Days::new(offset)))
        .map(|date| format!("{} {date}", day_name(&date)))
        .collect()
}

#[cfg(test)]
pub fn wib(at: DateTime<Utc>) -> Local {
    at.with_timezone(&DEFAULT_ZONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: &str) -> DateTime<Utc> {
        value.parse().unwrap()
    }

    fn here(value: &str, zone: Tz) -> Local {
        at(value).with_timezone(&zone)
    }

    #[test]
    fn memakai_tanggal_setempat_bukan_utc() {
        let now = here("2026-12-23T16:59:00Z", DEFAULT_ZONE);
        assert_eq!(moment(at("2026-12-23T16:59:00Z"), now), "hari ini 23.59");
        assert_eq!(moment(at("2026-12-23T17:00:00Z"), now), "besok 00.00");
    }

    #[test]
    fn pindah_zona_mengubah_jam_dan_hari() {
        let now = here("2026-12-23T15:30:00Z", Tz::Asia__Makassar);
        assert_eq!(moment(at("2026-12-23T15:59:00Z"), now), "hari ini 23.59");
        assert_eq!(moment(at("2026-12-23T16:59:00Z"), now), "besok 00.59");
        assert_eq!(day_start(now), at("2026-12-22T16:00:00Z"));
    }

    #[test]
    fn hari_lain_memakai_nama_dan_tanggal() {
        let now = here("2026-12-23T07:00:00Z", DEFAULT_ZONE);
        assert_eq!(
            moment(at("2026-12-25T10:30:00Z"), now),
            "Jumat, 25 Des 17.30"
        );
        assert_eq!(
            moment(at("2026-12-22T10:00:00Z"), now),
            "Selasa, 22 Des 17.00"
        );
        assert_eq!(
            moment(at("2027-01-09T10:00:00Z"), now),
            "Sabtu, 9 Jan 17.00"
        );
    }

    #[test]
    fn tanggal_yang_masih_jauh_menyebut_tahun() {
        let now = here("2026-12-23T07:00:00Z", DEFAULT_ZONE);
        assert_eq!(
            moment(at("2028-01-02T10:00:00Z"), now),
            "Minggu, 2 Jan 2028 17.00"
        );
    }

    #[test]
    fn jam_yang_dilompati_musim_panas_digeser() {
        let day = NaiveDate::from_ymd_opt(2027, 3, 14).unwrap();
        let time = NaiveTime::from_hms_opt(2, 30, 0).unwrap();
        assert_eq!(
            instant(day, time, Tz::America__New_York),
            at("2027-03-14T07:30:00Z")
        );
    }

    #[test]
    fn kalender_berisi_delapan_hari_mulai_hari_ini() {
        let days = calendar(here("2026-12-23T18:00:00Z", DEFAULT_ZONE));
        assert_eq!(days.len(), 8);
        assert_eq!(days[0], "Kamis 2026-12-24");
        assert_eq!(days[7], "Kamis 2026-12-31");
    }
}
