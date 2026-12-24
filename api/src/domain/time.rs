use chrono::{
    DateTime, Datelike, Days, Duration, FixedOffset, NaiveDate, NaiveTime, Timelike, Utc,
};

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

pub fn wib(at: DateTime<Utc>) -> DateTime<FixedOffset> {
    let offset = FixedOffset::east_opt(7 * 3600).expect("offset WIB sah");
    at.with_timezone(&offset)
}

pub fn from_wib(day: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    (day.and_time(time) - Duration::hours(7)).and_utc()
}

pub fn clock(at: DateTime<Utc>) -> String {
    let local = wib(at);
    format!("{:02}.{:02}", local.hour(), local.minute())
}

pub fn range(starts_at: DateTime<Utc>, ends_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    format!("{} sampai {}", moment(starts_at, now), clock(ends_at))
}

pub fn day_start(at: DateTime<Utc>) -> DateTime<Utc> {
    from_wib(wib(at).date_naive(), NaiveTime::MIN)
}

pub fn month_start(at: DateTime<Utc>) -> DateTime<Utc> {
    let day = wib(at).date_naive();
    from_wib(day - Days::new(u64::from(day.day0())), NaiveTime::MIN)
}

pub fn day_name(date: &impl Datelike) -> &'static str {
    DAYS[date.weekday().num_days_from_monday() as usize]
}

pub fn moment(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let local = wib(at);
    let clock = clock(at);
    let days = (local.date_naive() - wib(now).date_naive()).num_days();
    match days {
        0 => format!("hari ini {clock}"),
        1 => format!("besok {clock}"),
        _ => format!("{} {clock}", date(at)),
    }
}

pub fn date(at: DateTime<Utc>) -> String {
    let local = wib(at);
    let month = MONTHS[local.month0() as usize];
    format!("{}, {} {month}", day_name(&local), local.day())
}

pub fn weekday_name(weekday: i16) -> &'static str {
    usize::try_from(weekday - 1)
        .ok()
        .and_then(|index| DAYS.get(index))
        .copied()
        .unwrap_or_default()
}

pub fn calendar(now: DateTime<Utc>) -> Vec<String> {
    let today = wib(now).date_naive();
    (0..8)
        .filter_map(|offset| today.checked_add_days(Days::new(offset)))
        .map(|date| format!("{} {date}", day_name(&date)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: &str) -> DateTime<Utc> {
        value.parse().unwrap()
    }

    #[test]
    fn memakai_tanggal_wib_bukan_utc() {
        let now = at("2026-12-23T16:59:00Z");
        assert_eq!(moment(at("2026-12-23T16:59:00Z"), now), "hari ini 23.59");
        assert_eq!(moment(at("2026-12-23T17:00:00Z"), now), "besok 00.00");
    }

    #[test]
    fn hari_lain_memakai_nama_dan_tanggal() {
        let now = at("2026-12-23T07:00:00Z");
        assert_eq!(
            moment(at("2026-12-25T10:30:00Z"), now),
            "Jumat, 25 Des 17.30"
        );
        assert_eq!(
            moment(at("2026-12-22T10:00:00Z"), now),
            "Selasa, 22 Des 17.00"
        );
    }

    #[test]
    fn kalender_berisi_delapan_hari_mulai_hari_ini() {
        let days = calendar(at("2026-12-23T18:00:00Z"));
        assert_eq!(days.len(), 8);
        assert_eq!(days[0], "Kamis 2026-12-24");
        assert_eq!(days[7], "Kamis 2026-12-31");
    }
}
