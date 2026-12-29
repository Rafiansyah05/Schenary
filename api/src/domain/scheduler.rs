use std::collections::HashMap;

use chrono::{DateTime, Datelike, Days, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::time::{Local, day_in, hour, instant};

const MIN_CHUNK: i64 = 30;
const WHOLE_DAYS: u64 = 7;
const HORIZON_DAYS: u64 = 60;
const STEP_SECONDS: i64 = 300;
const FIXED_GRACE_MINUTES: i64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
}

impl Span {
    pub fn new(starts_at: DateTime<Utc>, minutes: i64) -> Self {
        Self {
            starts_at,
            ends_at: starts_at + Duration::minutes(minutes),
        }
    }

    pub fn minutes(&self) -> i64 {
        (self.ends_at - self.starts_at).num_minutes()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.starts_at < other.ends_at && other.starts_at < self.ends_at
    }

    pub fn widen(&self, minutes: i64) -> Self {
        Self {
            starts_at: self.starts_at - Duration::minutes(minutes),
            ends_at: self.ends_at + Duration::minutes(minutes),
        }
    }

    fn contains(&self, other: &Self) -> bool {
        self.starts_at <= other.starts_at && other.ends_at <= self.ends_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkWindow {
    pub weekday: i16,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusyWindow {
    pub label: String,
    pub weekday: i16,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
}

impl WorkWindow {
    fn span_on(&self, day: NaiveDate, zone: Tz) -> Option<Span> {
        window_on(self.weekday, (self.start_time, self.end_time), day, zone)
    }
}

impl BusyWindow {
    fn span_on(&self, day: NaiveDate, zone: Tz) -> Option<Span> {
        window_on(self.weekday, (self.start_time, self.end_time), day, zone)
    }
}

#[derive(Debug, Clone)]
pub struct Rules {
    pub work: Vec<WorkWindow>,
    pub busy: Vec<BusyWindow>,
    pub max_daily_min: i64,
    pub buffer_min: i64,
}

impl Rules {
    fn work_on(&self, day: NaiveDate, zone: Tz) -> impl Iterator<Item = Span> {
        self.work
            .iter()
            .filter_map(move |window| window.span_on(day, zone))
    }

    pub fn day_of(&self, at: DateTime<Utc>, zone: Tz) -> NaiveDate {
        let day = day_in(at, zone);
        day.pred_opt()
            .filter(|before| {
                self.work_on(*before, zone)
                    .any(|window| window.starts_at <= at && at < window.ends_at)
            })
            .unwrap_or(day)
    }
}

#[derive(Debug, Clone)]
pub struct Booking {
    pub span: Span,
    pub title: String,
    pub movable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayRange {
    pub first: NaiveDate,
    pub last: Option<NaiveDate>,
}

impl DayRange {
    fn iter(self) -> impl Iterator<Item = NaiveDate> {
        self.first
            .iter_days()
            .take_while(move |day| self.last.is_none_or(|last| *day <= last))
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    pub task_id: Uuid,
    pub title: String,
    pub due_at: Option<DateTime<Utc>>,
    pub fixed_start: Option<DateTime<Utc>>,
    pub first_day: Option<NaiveDate>,
    pub preferred: Option<DayRange>,
    pub minutes: i64,
    pub priority: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Problem {
    Deadline,
    NoRoom,
    Past,
    Outside { hours: Vec<String> },
    Conflict { with: String, movable: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub spans: Vec<Span>,
    pub over_limit: bool,
}

#[derive(Debug, Clone, Copy)]
struct Reach {
    days: DayRange,
    from: DateTime<Utc>,
    until: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct Board {
    rules: Rules,
    now: DateTime<Utc>,
    zone: Tz,
    bookings: Vec<Booking>,
    used: HashMap<NaiveDate, i64>,
}

pub fn sort_jobs(jobs: &mut [Job]) {
    jobs.sort_by_key(|job| {
        (
            job.fixed_start.is_none(),
            job.due_at.is_none(),
            job.due_at,
            job.priority,
        )
    });
}

impl Board {
    pub fn new(rules: Rules, now: Local) -> Self {
        Self {
            rules,
            now: now.to_utc(),
            zone: now.timezone(),
            bookings: Vec::new(),
            used: HashMap::new(),
        }
    }

    pub fn book(&mut self, booking: Booking) {
        self.spend(&booking.span);
        self.bookings.push(booking);
    }

    pub fn spend(&mut self, span: &Span) {
        *self.used.entry(self.day_of(span)).or_default() += span.minutes();
    }

    pub fn day_of(&self, span: &Span) -> NaiveDate {
        self.rules.day_of(span.starts_at, self.zone)
    }

    pub fn place(&mut self, job: &Job, ignore_limit: bool) -> Result<Placement, Problem> {
        let spans = match job.fixed_start {
            Some(start) => {
                let span = self.fixed(start, job.minutes)?;
                if job
                    .due_at
                    .is_some_and(|due| due > self.now && span.ends_at > due)
                {
                    return Err(Problem::Deadline);
                }
                vec![span]
            }
            None => self.flexible(job, ignore_limit)?,
        };
        for span in &spans {
            self.book(Booking {
                span: *span,
                title: job.title.clone(),
                movable: job.fixed_start.is_none(),
            });
        }
        let over_limit = spans
            .iter()
            .any(|span| self.used_on(self.day_of(span)) > self.rules.max_daily_min);
        Ok(Placement { spans, over_limit })
    }

    pub fn first_slot(
        &self,
        minutes: i64,
        from: DateTime<Utc>,
        due_at: Option<DateTime<Utc>>,
    ) -> Option<Span> {
        let days = DayRange {
            first: self.rules.day_of(from, self.zone),
            last: None,
        };
        let reach = Reach {
            days,
            from,
            until: due_at,
        };
        self.whole(minutes, self.within(reach, HORIZON_DAYS), false)
    }

    pub fn fixed(&self, start: DateTime<Utc>, minutes: i64) -> Result<Span, Problem> {
        if start < self.now - Duration::minutes(FIXED_GRACE_MINUTES) {
            return Err(Problem::Past);
        }
        let span = Span::new(start, minutes);
        if !self.is_active(&span) {
            return Err(Problem::Outside {
                hours: self.hours_on(day_in(start, self.zone)),
            });
        }
        if let Some(busy) = self.busy_conflict(&span) {
            return Err(Problem::Conflict {
                with: busy,
                movable: false,
            });
        }
        let clashes: Vec<&Booking> = self
            .bookings
            .iter()
            .filter(|booking| booking.span.overlaps(&span))
            .collect();
        match clashes.first() {
            None => Ok(span),
            Some(first) => Err(Problem::Conflict {
                with: first.title.clone(),
                movable: clashes.iter().all(|booking| booking.movable),
            }),
        }
    }

    pub fn is_active(&self, span: &Span) -> bool {
        let windows = days_between(span.starts_at, span.ends_at, self.zone)
            .flat_map(|day| self.rules.work_on(day, self.zone))
            .collect();
        merge(windows).iter().any(|window| window.contains(span))
    }

    fn hours_on(&self, day: NaiveDate) -> Vec<String> {
        self.rules
            .work
            .iter()
            .filter(|window| window.weekday == weekday(day))
            .map(|window| {
                format!(
                    "{} sampai {}",
                    hour(window.start_time),
                    hour(window.end_time)
                )
            })
            .collect()
    }

    fn flexible(&self, job: &Job, ignore_limit: bool) -> Result<Vec<Span>, Problem> {
        let due_at = job.due_at.filter(|due| *due > self.now);
        let today = self.rules.day_of(self.now, self.zone);
        let first = job.first_day.map_or(today, |day| day.max(today));
        let search = |days: DayRange| {
            let reach = Reach {
                days,
                from: round_up(self.now),
                until: due_at,
            };
            self.whole(job.minutes, self.within(reach, WHOLE_DAYS), ignore_limit)
                .map(|span| vec![span])
                .or_else(|| self.split(job.minutes, self.within(reach, HORIZON_DAYS), ignore_limit))
        };
        job.preferred
            .and_then(|days| {
                search(DayRange {
                    first: days.first.max(first),
                    ..days
                })
            })
            .or_else(|| search(DayRange { first, last: None }))
            .ok_or(if due_at.is_some() {
                Problem::Deadline
            } else {
                Problem::NoRoom
            })
    }

    fn within(&self, reach: Reach, ahead: u64) -> Reach {
        let horizon = reach.days.first + Days::new(ahead);
        let due_day = reach.until.map(|due| day_in(due, self.zone));
        let last = [reach.days.last, due_day]
            .into_iter()
            .flatten()
            .fold(horizon, NaiveDate::min);
        Reach {
            days: DayRange {
                last: Some(last),
                ..reach.days
            },
            ..reach
        }
    }

    fn whole(&self, minutes: i64, reach: Reach, ignore_limit: bool) -> Option<Span> {
        reach
            .days
            .iter()
            .filter(|day| ignore_limit || self.room_on(*day) >= minutes)
            .flat_map(|day| self.gaps(day, reach))
            .find(|gap| gap.minutes() >= minutes)
            .map(|gap| Span::new(gap.starts_at, minutes))
    }

    fn split(&self, minutes: i64, reach: Reach, ignore_limit: bool) -> Option<Vec<Span>> {
        let mut left = minutes;
        let mut spans = Vec::new();
        for day in reach.days.iter() {
            let mut room = if ignore_limit {
                i64::MAX
            } else {
                self.room_on(day)
            };
            for gap in self.gaps(day, reach) {
                let Some(chunk) = chunk(left, gap.minutes().min(room)) else {
                    continue;
                };
                spans.push(Span::new(gap.starts_at, chunk));
                left -= chunk;
                room -= chunk;
                if left == 0 {
                    return Some(spans);
                }
            }
        }
        None
    }

    fn gaps(&self, day: NaiveDate, reach: Reach) -> Vec<Span> {
        let mut free = merge(self.rules.work_on(day, self.zone).collect());
        let around = DayRange {
            first: day - Days::new(1),
            last: Some(day + Days::new(1)),
        };
        let blocked = around
            .iter()
            .flat_map(|day| self.busy_on(day).map(|(span, _)| span))
            .chain(
                self.bookings
                    .iter()
                    .map(|booking| booking.span.widen(self.rules.buffer_min)),
            );
        for block in blocked {
            free = free
                .into_iter()
                .flat_map(|gap| subtract(gap, &block))
                .collect();
        }
        free.into_iter()
            .map(|gap| Span {
                starts_at: gap.starts_at.max(reach.from),
                ends_at: reach
                    .until
                    .map_or(gap.ends_at, |until| gap.ends_at.min(until)),
            })
            .filter(|gap| gap.starts_at < gap.ends_at)
            .collect()
    }

    fn busy_on(&self, day: NaiveDate) -> impl Iterator<Item = (Span, &String)> {
        self.rules
            .busy
            .iter()
            .filter_map(move |busy| Some((busy.span_on(day, self.zone)?, &busy.label)))
    }

    fn busy_conflict(&self, span: &Span) -> Option<String> {
        days_between(span.starts_at, span.ends_at, self.zone)
            .flat_map(|day| self.busy_on(day))
            .find(|(busy, _)| busy.overlaps(span))
            .map(|(_, label)| label.clone())
    }

    fn used_on(&self, day: NaiveDate) -> i64 {
        self.used.get(&day).copied().unwrap_or(0)
    }

    pub fn room_on(&self, day: NaiveDate) -> i64 {
        (self.rules.max_daily_min - self.used_on(day)).max(0)
    }
}

pub fn round_up(at: DateTime<Utc>) -> DateTime<Utc> {
    let seconds = at.timestamp() + i64::from(at.timestamp_subsec_nanos() > 0);
    let rounded = seconds.div_euclid(STEP_SECONDS) * STEP_SECONDS;
    let extra = if rounded < seconds { STEP_SECONDS } else { 0 };
    DateTime::from_timestamp(rounded + extra, 0).unwrap_or(at)
}

fn chunk(left: i64, room: i64) -> Option<i64> {
    let smallest = left.min(MIN_CHUNK);
    if room >= left {
        return Some(left);
    }
    let size = room.min(left - MIN_CHUNK);
    (size >= smallest).then_some(size)
}

fn weekday(day: NaiveDate) -> i16 {
    i16::try_from(day.weekday().number_from_monday()).unwrap_or_default()
}

fn window_on(
    wanted: i16,
    (start, end): (NaiveTime, NaiveTime),
    day: NaiveDate,
    zone: Tz,
) -> Option<Span> {
    let last = day + Days::new(u64::from(end <= start));
    (wanted == weekday(day)).then(|| Span {
        starts_at: instant(day, start, zone),
        ends_at: instant(last, end, zone),
    })
}

fn days_between(
    from: DateTime<Utc>,
    until: DateTime<Utc>,
    zone: Tz,
) -> impl Iterator<Item = NaiveDate> {
    DayRange {
        first: day_in(from, zone) - Days::new(1),
        last: Some(day_in(until, zone)),
    }
    .iter()
}

fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|span| span.starts_at);
    let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.starts_at <= last.ends_at => {
                last.ends_at = last.ends_at.max(span.ends_at);
            }
            _ => merged.push(span),
        }
    }
    merged
}

fn subtract(gap: Span, block: &Span) -> Vec<Span> {
    if !gap.overlaps(block) {
        return vec![gap];
    }
    [
        Span {
            starts_at: gap.starts_at,
            ends_at: block.starts_at,
        },
        Span {
            starts_at: block.ends_at,
            ends_at: gap.ends_at,
        },
    ]
    .into_iter()
    .filter(|rest| rest.starts_at < rest.ends_at)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::time::wib;

    const NOW: &str = "2026-12-23T08:00:00+07:00";

    fn at(value: &str) -> DateTime<Utc> {
        format!("2026-12-{value}:00+07:00").parse().unwrap()
    }

    fn time(value: &str) -> NaiveTime {
        value.parse().unwrap()
    }

    fn rules() -> Rules {
        let windows = [("09:00:00", "12:00:00"), ("19:00:00", "22:00:00")];
        Rules {
            work: (1..=5)
                .flat_map(|weekday| {
                    windows.map(|(start, end)| WorkWindow {
                        weekday,
                        start_time: time(start),
                        end_time: time(end),
                    })
                })
                .collect(),
            busy: Vec::new(),
            max_daily_min: 300,
            buffer_min: 10,
        }
    }

    fn board() -> Board {
        Board::new(rules(), wib(NOW.parse().unwrap()))
    }

    fn job(minutes: i64) -> Job {
        Job {
            task_id: Uuid::nil(),
            title: "Tugas".to_owned(),
            due_at: None,
            fixed_start: None,
            first_day: None,
            preferred: None,
            minutes,
            priority: 2,
        }
    }

    fn due(minutes: i64, due_at: &str) -> Job {
        Job {
            due_at: Some(at(due_at)),
            ..job(minutes)
        }
    }

    fn fixed(minutes: i64, start: &str) -> Job {
        Job {
            fixed_start: Some(at(start)),
            ..job(minutes)
        }
    }

    fn place(board: &mut Board, job: &Job) -> Vec<(String, String)> {
        show(&board.place(job, false).unwrap().spans)
    }

    fn show(spans: &[Span]) -> Vec<(String, String)> {
        spans
            .iter()
            .map(|span| {
                (
                    wib(span.starts_at).format("%dT%H:%M").to_string(),
                    wib(span.ends_at).format("%dT%H:%M").to_string(),
                )
            })
            .collect()
    }

    fn slot(start: &str, end: &str) -> (String, String) {
        (start.to_owned(), end.to_owned())
    }

    #[test]
    fn memakai_celah_pertama_dan_memberi_jeda() {
        let mut board = board();
        assert_eq!(place(&mut board, &job(60)), [slot("23T09:00", "23T10:00")]);
        assert_eq!(place(&mut board, &job(60)), [slot("23T10:10", "23T11:10")]);
        assert_eq!(place(&mut board, &job(60)), [slot("23T19:00", "23T20:00")]);
    }

    #[test]
    fn hari_libur_dilewati() {
        let mut board = Board::new(rules(), wib(at("25T21:30")));
        assert_eq!(place(&mut board, &job(60)), [slot("28T09:00", "28T10:00")]);
    }

    #[test]
    fn batas_harian_penuh_pindah_ke_hari_kerja_berikutnya() {
        let mut board = board();
        place(&mut board, &job(180));
        place(&mut board, &job(120));
        assert_eq!(place(&mut board, &job(30)), [slot("24T09:00", "24T09:30")]);
    }

    #[test]
    fn blok_selesai_hari_ini_tetap_menghitung_batas() {
        let mut board = board();
        board.spend(&Span::new(at("23T05:00"), 280));
        assert_eq!(place(&mut board, &job(60)), [slot("24T09:00", "24T10:00")]);
    }

    #[test]
    fn tugas_panjang_dipecah_tanpa_sisa_terlalu_pendek() {
        let mut board = board();
        assert_eq!(
            place(&mut board, &job(310)),
            [
                slot("23T09:00", "23T12:00"),
                slot("23T19:00", "23T20:40"),
                slot("24T09:00", "24T09:30"),
            ]
        );
        assert_eq!(chunk(200, 180), Some(170));
        assert_eq!(chunk(45, 40), None);
        assert_eq!(chunk(20, 25), Some(20));
        assert_eq!(chunk(100, 29), None);
    }

    #[test]
    fn jam_sibuk_tidak_dipakai() {
        let mut rules = rules();
        rules.busy.push(BusyWindow {
            label: "Kuliah".to_owned(),
            weekday: 3,
            start_time: time("09:30:00"),
            end_time: time("11:00:00"),
        });
        let mut board = Board::new(rules, wib(NOW.parse().unwrap()));
        assert_eq!(place(&mut board, &job(60)), [slot("23T11:00", "23T12:00")]);
        assert_eq!(
            board.place(&fixed(60, "23T10:30"), false),
            Err(Problem::Conflict {
                with: "Kuliah".to_owned(),
                movable: false
            })
        );
    }

    #[test]
    fn tidak_muat_sebelum_deadline_diberitahukan() {
        let mut board = board();
        let result = board.place(&due(240, "23T12:00"), false);
        assert_eq!(result, Err(Problem::Deadline));
        assert_eq!(place(&mut board, &job(60)), [slot("23T09:00", "23T10:00")]);
    }

    #[test]
    fn batas_harian_hanya_dilewati_bila_diizinkan() {
        let mut board = board();
        place(&mut board, &job(180));
        place(&mut board, &job(110));
        let urgent = due(60, "23T23:00");
        assert_eq!(board.place(&urgent, false), Err(Problem::Deadline));
        let placed = board.place(&urgent, true).unwrap();
        assert!(placed.over_limit);
        assert_eq!(show(&placed.spans), [slot("23T21:00", "23T22:00")]);
    }

    #[test]
    fn jam_pilihan_di_luar_jam_aktif_ditolak() {
        let mut board = board();
        let outside = |hours: &[&str]| {
            Err(Problem::Outside {
                hours: hours.iter().map(|text| (*text).to_owned()).collect(),
            })
        };
        assert_eq!(board.place(&fixed(60, "26T15:00"), false), outside(&[]));
        let hours = ["09.00 sampai 12.00", "19.00 sampai 22.00"];
        assert_eq!(board.place(&fixed(120, "24T21:00"), false), outside(&hours));
        assert_eq!(
            place(&mut board, &fixed(120, "24T20:00")),
            [slot("24T20:00", "24T22:00")]
        );
        assert_eq!(
            board.place(&fixed(60, "24T21:00"), false),
            Err(Problem::Conflict {
                with: "Tugas".to_owned(),
                movable: false
            })
        );
        assert_eq!(
            place(&mut board, &fixed(60, "24T19:00")),
            [slot("24T19:00", "24T20:00")]
        );
    }

    fn night() -> Rules {
        Rules {
            work: (1..=7)
                .map(|weekday| WorkWindow {
                    weekday,
                    start_time: time("13:00:00"),
                    end_time: time("01:00:00"),
                })
                .collect(),
            ..rules()
        }
    }

    #[test]
    fn jam_aktif_melewati_tengah_malam_milik_hari_mulainya() {
        let mut board = Board::new(night(), wib(at("23T23:30")));
        assert_eq!(place(&mut board, &job(60)), [slot("23T23:30", "24T00:30")]);
        assert_eq!(place(&mut board, &job(60)), [slot("24T13:00", "24T14:00")]);
        assert_eq!(board.room_on("2026-12-23".parse().unwrap()), 240);

        let mut late = Board::new(night(), wib(at("24T00:10")));
        assert_eq!(place(&mut late, &job(30)), [slot("24T00:10", "24T00:40")]);
        let makassar = "2026-12-24T01:30:00Z".parse::<DateTime<Utc>>().unwrap();
        let mut moved = Board::new(rules(), makassar.with_timezone(&Tz::Asia__Makassar));
        assert_eq!(place(&mut moved, &job(60)), [slot("24T08:30", "24T09:30")]);
        assert_eq!(place(&mut late, &job(30)), [slot("24T13:00", "24T13:30")]);
    }

    #[test]
    fn di_luar_jam_malam_tidak_pernah_dipakai() {
        let mut board = Board::new(night(), wib(at("23T06:00")));
        assert_eq!(place(&mut board, &job(60)), [slot("23T13:00", "23T14:00")]);
        assert!(board.place(&fixed(60, "24T00:00"), false).is_ok());
        for start in ["24T00:30", "24T10:00", "24T12:30"] {
            assert_eq!(
                board.place(&fixed(60, start), false),
                Err(Problem::Outside {
                    hours: vec!["13.00 sampai 01.00".to_owned()]
                })
            );
        }
    }

    #[test]
    fn kegiatan_di_tanggal_tertentu_tidak_dimulai_sebelumnya() {
        let mut board = Board::new(night(), wib(at("23T14:00")));
        let on_day = Job {
            first_day: Some("2026-12-26".parse().unwrap()),
            ..due(60, "26T23:59")
        };
        assert_eq!(place(&mut board, &on_day), [slot("26T13:00", "26T14:00")]);
        let distant = Job {
            first_day: Some("2027-03-30".parse().unwrap()),
            ..job(60)
        };
        let placed = board.place(&distant, false).unwrap();
        assert_eq!(
            wib(placed.spans[0].starts_at).to_rfc3339(),
            "2027-03-30T13:00:00+07:00"
        );
    }

    #[test]
    fn jam_sibuk_malam_menutup_awal_hari_berikutnya() {
        let mut rules = night();
        rules.busy.push(BusyWindow {
            label: "Tidur awal".to_owned(),
            weekday: 3,
            start_time: time("22:00:00"),
            end_time: time("02:00:00"),
        });
        let mut board = Board::new(rules, wib(at("23T21:30")));
        assert_eq!(place(&mut board, &job(60)), [slot("24T13:00", "24T14:00")]);
        assert!(matches!(
            board.place(&fixed(30, "24T00:10"), false),
            Err(Problem::Conflict { movable: false, .. })
        ));
    }

    #[test]
    fn jam_pilihan_sendiri_yang_melewati_deadline_diberitahukan() {
        let wanted = Job {
            due_at: Some(at("24T20:30")),
            ..fixed(120, "24T19:30")
        };
        assert_eq!(board().place(&wanted, false), Err(Problem::Deadline));
    }

    #[test]
    fn jam_yang_sudah_lewat_ditolak() {
        assert_eq!(
            board().place(&fixed(60, "23T07:00"), false),
            Err(Problem::Past)
        );
        let mut started = Board::new(rules(), wib(at("23T09:05")));
        assert!(started.place(&fixed(60, "23T09:00"), false).is_ok());
    }

    #[test]
    fn deadline_yang_sudah_lewat_dijadwalkan_secepatnya() {
        assert_eq!(
            place(&mut board(), &due(60, "22T12:00")),
            [slot("23T09:00", "23T10:00")]
        );
    }

    #[test]
    fn mulai_dibulatkan_ke_lima_menit() {
        let mut board = Board::new(rules(), wib("2026-12-23T09:01:10+07:00".parse().unwrap()));
        assert_eq!(place(&mut board, &job(30)), [slot("23T09:05", "23T09:35")]);
        assert_eq!(round_up(at("23T09:05")), at("23T09:05"));
    }

    #[test]
    fn jam_aktif_mengikuti_zona_setempat_di_sekitar_tengah_malam_utc() {
        let mut board = Board::new(rules(), wib("2026-12-24T01:30:00Z".parse().unwrap()));
        assert_eq!(place(&mut board, &job(60)), [slot("24T09:00", "24T10:00")]);
        let mut late = Board::new(rules(), wib("2026-12-23T17:30:00Z".parse().unwrap()));
        assert_eq!(place(&mut late, &job(60)), [slot("24T09:00", "24T10:00")]);
    }

    #[test]
    fn rentang_yang_menempel_dianggap_satu() {
        let mut rules = rules();
        rules.work.push(WorkWindow {
            weekday: 3,
            start_time: time("12:00:00"),
            end_time: time("13:00:00"),
        });
        let mut board = Board::new(rules, wib(NOW.parse().unwrap()));
        assert_eq!(place(&mut board, &job(240)), [slot("23T09:00", "23T13:00")]);
    }

    #[test]
    fn urutan_deadline_lalu_prioritas() {
        let mut jobs = [
            Job {
                priority: 1,
                ..job(1)
            },
            Job {
                priority: 3,
                ..due(2, "25T10:00")
            },
            Job {
                priority: 1,
                ..due(3, "25T10:00")
            },
            due(4, "24T10:00"),
            fixed(5, "26T10:00"),
        ];
        sort_jobs(&mut jobs);
        assert_eq!(jobs.map(|job| job.minutes), [5, 4, 3, 2, 1]);
    }

    #[test]
    fn tanpa_jam_kerja_tidak_ada_ruang() {
        let mut rules = rules();
        rules.work.clear();
        let mut board = Board::new(rules, wib(NOW.parse().unwrap()));
        assert_eq!(board.place(&job(30), false), Err(Problem::NoRoom));
    }

    #[test]
    fn hasil_acak_tidak_pernah_melanggar_aturan() {
        let mut seed: u64 = 42;
        let mut random = |limit: u64| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            i64::try_from((seed >> 33) % limit).unwrap()
        };
        for _ in 0..200 {
            let mut board = board();
            let mut spans: Vec<Span> = Vec::new();
            for _ in 0..12 {
                let minutes = 5 + random(400);
                let deadline =
                    NOW.parse::<DateTime<Utc>>().unwrap() + Duration::minutes(random(9000));
                let wanted = Job {
                    due_at: Some(deadline),
                    ..job(minutes)
                };
                if let Ok(placed) = board.place(&wanted, false) {
                    assert_eq!(placed.spans.iter().map(Span::minutes).sum::<i64>(), minutes);
                    assert!(!placed.over_limit);
                    for span in &placed.spans {
                        assert!(
                            span.ends_at <= deadline.max(at("23T08:00"))
                                || deadline <= at("23T08:00")
                        );
                        assert!(span.minutes() >= MIN_CHUNK.min(minutes));
                        assert!(board.is_active(span));
                    }
                    spans.extend(placed.spans);
                }
            }
            spans.sort_by_key(|span| span.starts_at);
            for pair in spans.windows(2) {
                assert!(pair[1].starts_at - pair[0].ends_at >= Duration::minutes(10));
            }
            let mut totals: HashMap<NaiveDate, i64> = HashMap::new();
            for span in &spans {
                *totals.entry(board.day_of(span)).or_default() += span.minutes();
            }
            assert!(totals.values().all(|total| *total <= 300));
        }
    }
}
