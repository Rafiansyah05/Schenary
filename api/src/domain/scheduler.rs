use std::collections::HashMap;

use chrono::{DateTime, Datelike, Days, Duration, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::time::{from_wib, wib};

const MIN_CHUNK: i64 = 30;
const WHOLE_DAYS: i64 = 7;
const HORIZON_DAYS: i64 = 60;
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

    pub fn day(&self) -> NaiveDate {
        wib(self.starts_at).date_naive()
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

#[derive(Debug, Clone)]
pub struct Rules {
    pub work: Vec<WorkWindow>,
    pub busy: Vec<BusyWindow>,
    pub max_daily_min: i64,
    pub buffer_min: i64,
}

#[derive(Debug, Clone)]
pub struct Booking {
    pub span: Span,
    pub title: String,
    pub movable: bool,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub task_id: Uuid,
    pub title: String,
    pub due_at: Option<DateTime<Utc>>,
    pub fixed_start: Option<DateTime<Utc>>,
    pub not_before: Option<DateTime<Utc>>,
    pub preferred: Option<Span>,
    pub minutes: i64,
    pub priority: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Problem {
    Deadline,
    NoRoom,
    Past,
    Conflict { with: String, movable: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub spans: Vec<Span>,
    pub over_limit: bool,
}

#[derive(Debug, Clone)]
pub struct Board {
    rules: Rules,
    now: DateTime<Utc>,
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
    pub fn new(rules: Rules, now: DateTime<Utc>) -> Self {
        Self {
            rules,
            now,
            bookings: Vec::new(),
            used: HashMap::new(),
        }
    }

    pub fn book(&mut self, booking: Booking) {
        self.spend(&booking.span);
        self.bookings.push(booking);
    }

    pub fn spend(&mut self, span: &Span) {
        *self.used.entry(span.day()).or_default() += span.minutes();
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
            .any(|span| self.used_on(span.day()) > self.rules.max_daily_min);
        Ok(Placement { spans, over_limit })
    }

    pub fn first_slot(
        &self,
        minutes: i64,
        from: DateTime<Utc>,
        due_at: Option<DateTime<Utc>>,
    ) -> Option<Span> {
        self.whole(minutes, from, self.limit(due_at, HORIZON_DAYS), false)
    }

    pub fn fixed(&self, start: DateTime<Utc>, minutes: i64) -> Result<Span, Problem> {
        if start < self.now - Duration::minutes(FIXED_GRACE_MINUTES) {
            return Err(Problem::Past);
        }
        let span = Span::new(start, minutes);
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

    fn flexible(&self, job: &Job, ignore_limit: bool) -> Result<Vec<Span>, Problem> {
        let due_at = job.due_at.filter(|due| *due > self.now);
        let from = round_up(job.not_before.map_or(self.now, |start| start.max(self.now)));
        job.preferred
            .and_then(|window| {
                let from = from.max(window.starts_at);
                self.search(job.minutes, from, Some(window.ends_at), ignore_limit)
            })
            .or_else(|| self.search(job.minutes, from, due_at, ignore_limit))
            .ok_or(if due_at.is_some() {
                Problem::Deadline
            } else {
                Problem::NoRoom
            })
    }

    fn search(
        &self,
        minutes: i64,
        from: DateTime<Utc>,
        until: Option<DateTime<Utc>>,
        ignore_limit: bool,
    ) -> Option<Vec<Span>> {
        self.whole(minutes, from, self.limit(until, WHOLE_DAYS), ignore_limit)
            .map(|span| vec![span])
            .or_else(|| self.split(minutes, from, self.limit(until, HORIZON_DAYS), ignore_limit))
    }

    fn limit(&self, due_at: Option<DateTime<Utc>>, days: i64) -> DateTime<Utc> {
        let horizon = self.now + Duration::days(days);
        due_at.map_or(horizon, |due| due.min(horizon))
    }

    fn whole(
        &self,
        minutes: i64,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
        ignore_limit: bool,
    ) -> Option<Span> {
        days_between(from, until)
            .filter(|day| ignore_limit || self.room_on(*day) >= minutes)
            .flat_map(|day| self.gaps(day, from, until))
            .find(|gap| gap.minutes() >= minutes)
            .map(|gap| Span::new(gap.starts_at, minutes))
    }

    fn split(
        &self,
        minutes: i64,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
        ignore_limit: bool,
    ) -> Option<Vec<Span>> {
        let mut left = minutes;
        let mut spans = Vec::new();
        for day in days_between(from, until) {
            let mut room = if ignore_limit {
                i64::MAX
            } else {
                self.room_on(day)
            };
            for gap in self.gaps(day, from, until) {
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

    fn gaps(&self, day: NaiveDate, from: DateTime<Utc>, until: DateTime<Utc>) -> Vec<Span> {
        let mut free = merge(
            self.rules
                .work
                .iter()
                .filter(|window| window.weekday == weekday(day))
                .map(|window| daily(day, window.start_time, window.end_time))
                .collect(),
        );
        let blocked = self
            .rules
            .busy
            .iter()
            .filter(|busy| busy.weekday == weekday(day))
            .map(|busy| daily(day, busy.start_time, busy.end_time))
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
                starts_at: gap.starts_at.max(from),
                ends_at: gap.ends_at.min(until),
            })
            .filter(|gap| gap.starts_at < gap.ends_at)
            .collect()
    }

    fn busy_conflict(&self, span: &Span) -> Option<String> {
        days_between(span.starts_at, span.ends_at)
            .flat_map(|day| {
                self.rules
                    .busy
                    .iter()
                    .filter(move |busy| busy.weekday == weekday(day))
                    .map(move |busy| (daily(day, busy.start_time, busy.end_time), &busy.label))
            })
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

fn daily(day: NaiveDate, start: NaiveTime, end: NaiveTime) -> Span {
    Span {
        starts_at: from_wib(day, start),
        ends_at: from_wib(day, end),
    }
}

fn days_between(from: DateTime<Utc>, until: DateTime<Utc>) -> impl Iterator<Item = NaiveDate> {
    let last = wib(until).date_naive();
    std::iter::successors(Some(wib(from).date_naive()), |day| {
        day.checked_add_days(Days::new(1))
    })
    .take_while(move |day| *day <= last)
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
        Board::new(rules(), NOW.parse().unwrap())
    }

    fn job(minutes: i64) -> Job {
        Job {
            task_id: Uuid::nil(),
            title: "Tugas".to_owned(),
            due_at: None,
            fixed_start: None,
            not_before: None,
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
        let mut board = Board::new(rules(), at("25T21:30"));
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
        let mut board = Board::new(rules, NOW.parse().unwrap());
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
    fn jam_pilihan_sendiri_boleh_di_luar_jam_kerja() {
        let mut board = board();
        assert_eq!(
            place(&mut board, &fixed(120, "26T15:00")),
            [slot("26T15:00", "26T17:00")]
        );
        assert_eq!(
            board.place(&fixed(60, "26T16:00"), false),
            Err(Problem::Conflict {
                with: "Tugas".to_owned(),
                movable: false
            })
        );
        assert_eq!(
            place(&mut board, &fixed(60, "26T17:00")),
            [slot("26T17:00", "26T18:00")]
        );
    }

    #[test]
    fn jam_pilihan_sendiri_yang_melewati_deadline_diberitahukan() {
        let wanted = Job {
            due_at: Some(at("24T16:00")),
            ..fixed(120, "24T15:00")
        };
        assert_eq!(board().place(&wanted, false), Err(Problem::Deadline));
    }

    #[test]
    fn jam_yang_sudah_lewat_ditolak() {
        assert_eq!(
            board().place(&fixed(60, "23T07:00"), false),
            Err(Problem::Past)
        );
        assert!(board().place(&fixed(60, "23T07:55"), false).is_ok());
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
        let mut board = Board::new(rules(), "2026-12-23T09:01:10+07:00".parse().unwrap());
        assert_eq!(place(&mut board, &job(30)), [slot("23T09:05", "23T09:35")]);
        assert_eq!(round_up(at("23T09:05")), at("23T09:05"));
    }

    #[test]
    fn jam_kerja_mengikuti_wib_di_sekitar_tengah_malam_utc() {
        let mut board = Board::new(rules(), "2026-12-24T01:30:00Z".parse().unwrap());
        assert_eq!(place(&mut board, &job(60)), [slot("24T09:00", "24T10:00")]);
        let mut late = Board::new(rules(), "2026-12-23T17:30:00Z".parse().unwrap());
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
        let mut board = Board::new(rules, NOW.parse().unwrap());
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
        let mut board = Board::new(rules, NOW.parse().unwrap());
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
                        assert!(rules().work.iter().any(|window| {
                            let hours = daily(span.day(), window.start_time, window.end_time);
                            window.weekday == weekday(span.day())
                                && hours.starts_at <= span.starts_at
                                && span.ends_at <= hours.ends_at
                        }));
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
                *totals.entry(span.day()).or_default() += span.minutes();
            }
            assert!(totals.values().all(|total| *total <= 300));
        }
    }
}
