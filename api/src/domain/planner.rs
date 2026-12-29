use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Days, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    model::{Block, BlockStatus, Task},
    scheduler::{
        Board, Booking, DayRange, Job, Placement, Problem, Rules, Span, round_up, sort_jobs,
    },
    time::{Local, day_in},
};

const SNOOZE_MINUTES: i64 = 30;
const MARGIN_DAYS: u64 = 3;
const ROUTINE_WARNING_DAYS: u64 = 6;

pub type Results = HashMap<Uuid, Result<Placement, Problem>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Place,
    OverLimit,
    Shift,
    AnyTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arrangement {
    pub placement: Placement,
    pub shifted: Vec<(String, DateTime<Utc>)>,
}

#[derive(Debug, Clone)]
pub struct Planner {
    now: Local,
    rules: Option<Rules>,
    tasks: Vec<Task>,
    blocks: Vec<Block>,
    added: Vec<Uuid>,
    moved: Vec<Uuid>,
    shifted: Vec<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct Overview<'a> {
    pub current: Option<&'a Block>,
    pub next: Vec<&'a Block>,
}

pub fn is_open(status: BlockStatus) -> bool {
    matches!(status, BlockStatus::Planned | BlockStatus::InProgress)
}

pub fn is_overdue(block: &Block, now: Local) -> bool {
    is_open(block.status) && block.due_at.is_some_and(|due| due < now)
}

fn is_missed(block: &Block, now: Local) -> bool {
    block.status == BlockStatus::Planned && block.ends_at <= now
}

fn span(block: &Block) -> Span {
    Span {
        starts_at: block.starts_at,
        ends_at: block.ends_at,
    }
}

impl Planner {
    pub fn new(rules: Option<Rules>, tasks: Vec<Task>, blocks: Vec<Block>, now: Local) -> Self {
        Self {
            now,
            rules,
            tasks,
            blocks,
            added: Vec::new(),
            moved: Vec::new(),
            shifted: Vec::new(),
        }
    }

    pub fn now(&self) -> Local {
        self.now
    }

    pub fn moved(&self) -> &[Uuid] {
        &self.moved
    }

    pub fn shifted(&self) -> Vec<(String, DateTime<Utc>)> {
        self.shifted
            .iter()
            .filter_map(|id| Some((self.task(*id)?.title.clone(), self.starts_at(*id)?)))
            .collect()
    }

    pub fn added(&self) -> Vec<&Block> {
        self.blocks
            .iter()
            .filter(|block| self.added.contains(&block.id))
            .collect()
    }

    pub fn task(&self, id: Uuid) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn occurrences(&self, routine_id: Uuid) -> impl Iterator<Item = &Task> {
        self.tasks
            .iter()
            .filter(move |task| task.routine_id == Some(routine_id))
    }

    pub fn starts_at(&self, task_id: Uuid) -> Option<DateTime<Utc>> {
        self.open()
            .filter(|block| block.task_id == task_id)
            .map(|block| block.starts_at)
            .min()
    }

    pub fn ends_after(&self, task_id: Uuid, due_at: DateTime<Utc>) -> bool {
        self.open()
            .any(|block| block.task_id == task_id && block.ends_at > due_at)
    }

    pub fn release(&mut self, task_id: Uuid) {
        self.take(|block| block.task_id == task_id && block.status == BlockStatus::Planned);
    }

    pub fn release_movable(&mut self) {
        let movable = self.movable();
        self.take(|block| movable.contains(&block.id));
    }

    pub fn release_routines(&mut self) {
        let habits: Vec<Uuid> = self
            .tasks
            .iter()
            .filter(|task| task.routine_id.is_some())
            .map(|task| task.id)
            .collect();
        for id in habits {
            self.release(id);
        }
    }

    pub fn release_outside(&mut self) {
        let Some(board) = self.board(&HashSet::new()) else {
            return;
        };
        let now = self.now;
        self.take(|block| {
            block.status == BlockStatus::Planned
                && block.starts_at > now
                && !board.is_active(&span(block))
        });
    }

    fn day_of(&self, at: DateTime<Utc>) -> NaiveDate {
        let zone = self.now.timezone();
        self.rules
            .as_ref()
            .map_or_else(|| day_in(at, zone), |rules| rules.day_of(at, zone))
    }

    fn today(&self) -> NaiveDate {
        self.day_of(self.now.to_utc())
    }

    pub fn fill(&mut self) -> Results {
        let mut jobs: Vec<Job> = self.waiting().map(|task| self.job(task)).collect();
        sort_jobs(&mut jobs);
        let mut results = Results::new();
        for job in jobs {
            let Some(mut board) = self.board(&HashSet::new()) else {
                return results;
            };
            let result = match board.place(&job, false) {
                Ok(placement) => {
                    self.add(&job, &placement.spans);
                    Ok(placement)
                }
                Err(problem @ (Problem::Deadline | Problem::Conflict { movable: true, .. })) => {
                    self.shift(&job)
                        .map(|arrangement| arrangement.placement)
                        .map_err(|_| problem)
                }
                Err(problem) => Err(problem),
            };
            results.insert(job.task_id, result);
        }
        for (id, result) in &mut results {
            if let Ok(placement) = result {
                placement.spans = self.added_spans(*id);
            }
        }
        self.shifted.retain(|id| !results.contains_key(id));
        results
    }

    fn added_spans(&self, task_id: Uuid) -> Vec<Span> {
        let mut spans: Vec<Span> = self
            .added()
            .into_iter()
            .filter(|block| block.task_id == task_id)
            .map(span)
            .collect();
        spans.sort_by_key(|span| span.starts_at);
        spans
    }

    pub fn stuck(&self) -> Vec<(&Task, Option<Problem>)> {
        let Some(board) = self.board(&HashSet::new()) else {
            return Vec::new();
        };
        let last = self.today() + Days::new(ROUTINE_WARNING_DAYS);
        self.waiting()
            .filter(|task| {
                task.routine_id.is_none() || task.starts_on.is_none_or(|day| day <= last)
            })
            .map(|task| (task, board.clone().place(&self.job(task), false).err()))
            .collect()
    }

    pub fn choices(&self, task_id: Uuid) -> Vec<Choice> {
        let works = |choice: &Choice| self.clone().arrange(task_id, *choice).is_ok();
        if works(&Choice::Place) {
            return vec![Choice::Place];
        }
        [Choice::OverLimit, Choice::Shift, Choice::AnyTime]
            .into_iter()
            .filter(works)
            .collect()
    }

    pub fn arrange(&mut self, task_id: Uuid, choice: Choice) -> Result<Arrangement, Problem> {
        let mut job = self
            .waiting()
            .find(|task| task.id == task_id)
            .map(|task| self.job(task))
            .ok_or(Problem::NoRoom)?;
        if choice == Choice::Shift {
            return self.shift(&job);
        }
        if choice == Choice::AnyTime {
            let start = job.fixed_start.take().ok_or(Problem::NoRoom)?;
            job.first_day = job.first_day.or(Some(self.day_of(start)));
        }
        let placement = self
            .board(&HashSet::new())
            .ok_or(Problem::NoRoom)?
            .place(&job, choice == Choice::OverLimit)?;
        self.add(&job, &placement.spans);
        Ok(Arrangement {
            placement,
            shifted: Vec::new(),
        })
    }

    pub fn later(&self, block: &Block) -> Option<Span> {
        let board = self.board(&HashSet::from([block.id]))?;
        let task = self.task(block.task_id)?;
        let due_at = task.due_at.filter(|due| *due > self.now);
        let from =
            round_up(self.now.to_utc().max(block.starts_at) + Duration::minutes(SNOOZE_MINUTES));
        let minutes = span(block).minutes();
        task.fixed_start
            .and_then(|_| board.fixed(from, minutes).ok())
            .filter(|span| due_at.is_none_or(|due| span.ends_at <= due))
            .or_else(|| board.first_slot(minutes, from, due_at))
    }

    pub fn active(&self) -> Option<&Block> {
        self.open()
            .filter(|block| block.status == BlockStatus::InProgress || block.starts_at <= self.now)
            .max_by_key(|block| (block.status == BlockStatus::InProgress, block.starts_at))
    }

    pub fn overview(&self) -> Overview<'_> {
        let current = self.active().filter(|block| !is_missed(block, self.now));
        let mut coming: Vec<&Block> = self
            .open()
            .filter(|block| current.is_none_or(|current| current.id != block.id))
            .filter(|block| !is_missed(block, self.now))
            .collect();
        coming.sort_by_key(|block| block.starts_at);
        let today = self.today();
        let mut next: Vec<&Block> = coming
            .iter()
            .copied()
            .filter(|block| self.day_of(block.starts_at) == today)
            .collect();
        if next.is_empty() {
            next.extend(coming.first());
        }
        Overview { current, next }
    }

    pub fn on_day(&self, ahead: u64) -> Vec<&Block> {
        let day = self.today() + Days::new(ahead);
        let mut blocks: Vec<&Block> = self
            .open()
            .filter(|block| self.day_of(block.starts_at) == day)
            .collect();
        blocks.sort_by_key(|block| block.starts_at);
        blocks
    }

    fn open(&self) -> impl Iterator<Item = &Block> {
        self.blocks.iter().filter(|block| is_open(block.status))
    }

    fn waiting(&self) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(|task| self.missing(task) > 0)
    }

    fn missing(&self, task: &Task) -> i64 {
        let minutes = |wanted: fn(BlockStatus) -> bool| -> i64 {
            self.blocks
                .iter()
                .filter(|block| block.task_id == task.id && wanted(block.status))
                .map(|block| span(block).minutes())
                .sum()
        };
        let total = i64::from(task.duration_min);
        let left = total - minutes(|status| status == BlockStatus::Done);
        match minutes(is_open) {
            0 if left <= 0 => total,
            open => left - open,
        }
    }

    fn job(&self, task: &Task) -> Job {
        Job {
            task_id: task.id,
            title: task.title.clone(),
            due_at: task.due_at,
            fixed_start: task.fixed_start,
            first_day: task.starts_on,
            preferred: self.preferred(task),
            minutes: self.missing(task),
            priority: task.priority,
        }
    }

    fn preferred(&self, task: &Task) -> Option<DayRange> {
        let first = self.today() + Days::new(1);
        let last = task
            .due_at
            .map(|due| day_in(due, self.now.timezone()) - Days::new(MARGIN_DAYS));
        let begins_then = task.starts_on.is_some() && last.is_none();
        (task.routine_id.is_none() && !begins_then && last.is_none_or(|last| first <= last))
            .then_some(DayRange { first, last })
    }

    fn movable(&self) -> HashSet<Uuid> {
        self.open()
            .filter(|block| block.status == BlockStatus::Planned && block.starts_at > self.now)
            .filter(|block| {
                self.task(block.task_id)
                    .is_some_and(|task| task.fixed_start.is_none())
            })
            .map(|block| block.id)
            .collect()
    }

    fn board(&self, without: &HashSet<Uuid>) -> Option<Board> {
        let mut board = Board::new(self.rules.clone()?, self.now);
        let movable = self.movable();
        for block in self
            .blocks
            .iter()
            .filter(|block| !without.contains(&block.id))
        {
            if is_open(block.status) {
                board.book(Booking {
                    span: span(block),
                    title: block.title.clone(),
                    movable: movable.contains(&block.id),
                });
            } else if block.status == BlockStatus::Done {
                board.spend(&span(block));
            }
        }
        Some(board)
    }

    fn shift(&mut self, job: &Job) -> Result<Arrangement, Problem> {
        let movable = self.movable();
        let buffer = self.rules.as_ref().map_or(0, |rules| rules.buffer_min);
        let mut board = self.board(&movable).ok_or(Problem::NoRoom)?;
        let placement = board.place(job, false)?;
        let mut candidates: Vec<&Block> = self
            .blocks
            .iter()
            .filter(|block| movable.contains(&block.id))
            .collect();
        candidates.sort_by_key(|block| block.starts_at);

        let mut displaced = HashSet::new();
        let mut minutes: HashMap<Uuid, i64> = HashMap::new();
        for block in candidates {
            let wanted = span(block);
            let pushed = placement.spans.iter().any(|taken| {
                taken.widen(buffer).overlaps(&wanted)
                    || (board.day_of(taken) == board.day_of(&wanted)
                        && board.room_on(board.day_of(&wanted)) < wanted.minutes())
            });
            if pushed {
                displaced.insert(block.id);
                *minutes.entry(block.task_id).or_default() += wanted.minutes();
            } else {
                board.book(Booking {
                    span: wanted,
                    title: block.title.clone(),
                    movable: true,
                });
            }
        }

        let mut others: Vec<Job> = minutes
            .into_iter()
            .filter_map(|(task_id, minutes)| {
                self.task(task_id).map(|task| Job {
                    minutes,
                    ..self.job(task)
                })
            })
            .collect();
        sort_jobs(&mut others);
        let replaced = others
            .into_iter()
            .map(|other| board.place(&other, false).map(|placed| (other, placed)))
            .collect::<Result<Vec<_>, _>>()?;

        self.take(|block| displaced.contains(&block.id));
        self.add(job, &placement.spans);
        let mut shifted = Vec::with_capacity(replaced.len());
        for (other, placed) in replaced {
            self.add(&other, &placed.spans);
            if !self.shifted.contains(&other.task_id) {
                self.shifted.push(other.task_id);
            }
            shifted.extend(
                placed
                    .spans
                    .first()
                    .map(|first| (other.title, first.starts_at)),
            );
        }
        Ok(Arrangement { placement, shifted })
    }

    fn take(&mut self, wanted: impl Fn(&Block) -> bool) {
        let moved = &mut self.moved;
        self.blocks.retain(|block| {
            let taken = wanted(block);
            if taken {
                moved.push(block.id);
            }
            !taken
        });
    }

    fn add(&mut self, job: &Job, spans: &[Span]) {
        let miss_count = self.task(job.task_id).map_or(0, |task| task.miss_count);
        for span in spans {
            let id = Uuid::new_v4();
            self.added.push(id);
            self.blocks.push(Block {
                id,
                task_id: job.task_id,
                title: job.title.clone(),
                starts_at: span.starts_at,
                ends_at: span.ends_at,
                status: BlockStatus::Planned,
                snooze_count: 0,
                due_at: job.due_at,
                miss_count,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{model::TaskStatus, scheduler::WorkWindow, time::wib};

    fn at(value: &str) -> DateTime<Utc> {
        format!("2026-12-{value}:00+07:00").parse().unwrap()
    }

    fn rules() -> Rules {
        Rules {
            work: (1..=5)
                .map(|weekday| WorkWindow {
                    weekday,
                    start_time: "09:00:00".parse().unwrap(),
                    end_time: "17:00:00".parse().unwrap(),
                })
                .collect(),
            busy: Vec::new(),
            max_daily_min: 180,
            buffer_min: 10,
        }
    }

    fn task(id: u128, minutes: i32, due: Option<&str>) -> Task {
        Task {
            id: Uuid::from_u128(id),
            parent_id: None,
            title: format!("T{id}"),
            due_at: due.map(at),
            fixed_start: None,
            duration_min: minutes,
            priority: 2,
            status: TaskStatus::Active,
            miss_count: 0,
            completed_at: None,
            scheduled_at: None,
            routine_id: None,
            starts_on: None,
        }
    }

    fn block(task: u128, start: &str, minutes: i64, status: BlockStatus) -> Block {
        Block {
            id: Uuid::from_u128(task * 100 + u128::try_from(minutes).unwrap()),
            task_id: Uuid::from_u128(task),
            title: format!("T{task}"),
            starts_at: at(start),
            ends_at: at(start) + Duration::minutes(minutes),
            status,
            snooze_count: 0,
            due_at: None,
            miss_count: 0,
        }
    }

    fn planner(tasks: Vec<Task>, blocks: Vec<Block>, now: &str) -> Planner {
        Planner::new(Some(rules()), tasks, blocks, wib(at(now)))
    }

    fn start(planner: &Planner, task: u128) -> String {
        planner
            .starts_at(Uuid::from_u128(task))
            .map_or("-".to_owned(), |at| wib(at).format("%dT%H:%M").to_string())
    }

    #[test]
    fn belum_diatur_tidak_menjadwalkan() {
        let mut planner = Planner::new(
            None,
            vec![task(1, 60, None)],
            Vec::new(),
            wib(at("23T08:00")),
        );
        assert!(planner.fill().is_empty());
        assert!(planner.added().is_empty());
        assert!(planner.stuck().is_empty());
    }

    #[test]
    fn hanya_mengisi_yang_belum_terjadwal() {
        let existing = block(1, "23T09:00", 60, BlockStatus::Planned);
        let mut planner = planner(
            vec![task(1, 60, None), task(2, 60, None)],
            vec![existing],
            "23T08:00",
        );
        let results = planner.fill();
        assert_eq!(results.len(), 1);
        assert_eq!(start(&planner, 2), "24T09:00");
        assert_eq!(planner.added().len(), 1);
    }

    #[test]
    fn sesi_yang_sudah_selesai_dikurangkan() {
        let mut planner = planner(
            vec![task(1, 120, None)],
            vec![block(1, "22T09:00", 80, BlockStatus::Done)],
            "23T08:00",
        );
        planner.fill();
        assert_eq!(span(planner.added()[0]).minutes(), 40);
    }

    #[test]
    fn tugas_yang_diaktifkan_lagi_dijadwalkan_penuh() {
        let mut planner = planner(
            vec![task(1, 60, None)],
            vec![block(1, "23T09:00", 60, BlockStatus::Done)],
            "23T10:00",
        );
        planner.fill();
        assert_eq!(start(&planner, 1), "24T09:00");
    }

    #[test]
    fn menggeser_tugas_yang_lebih_longgar() {
        let mut planner = planner(
            vec![task(1, 180, None), task(2, 60, Some("23T17:00"))],
            vec![block(1, "23T09:00", 180, BlockStatus::Planned)],
            "23T08:00",
        );
        assert!(planner.fill()[&Uuid::from_u128(2)].is_ok());
        assert_eq!(planner.shifted(), [("T1".to_owned(), at("24T09:00"))]);
        assert_eq!(start(&planner, 2), "23T09:00");
        assert_eq!(start(&planner, 1), "24T09:00");
        assert_eq!(planner.moved().len(), 1);
    }

    #[test]
    fn tidak_menawarkan_geser_bila_merusak_deadline_lain() {
        let mut planner = planner(
            vec![
                task(1, 180, Some("23T17:00")),
                task(2, 60, Some("23T17:00")),
            ],
            vec![block(1, "23T09:00", 180, BlockStatus::Planned)],
            "23T08:00",
        );
        planner.fill();
        assert_eq!(planner.choices(Uuid::from_u128(2)), [Choice::OverLimit]);
        assert!(planner.moved().is_empty());
    }

    #[test]
    fn jam_pilihan_menggeser_tugas_yang_jamnya_bebas() {
        let mut wanted = task(2, 60, None);
        wanted.fixed_start = Some(at("23T09:30"));
        let mut planner = planner(
            vec![task(1, 60, None), wanted],
            vec![block(1, "23T09:00", 60, BlockStatus::Planned)],
            "23T08:00",
        );
        assert!(planner.fill()[&Uuid::from_u128(2)].is_ok());
        assert_eq!(start(&planner, 2), "23T09:30");
        assert_eq!(start(&planner, 1), "24T09:00");
    }

    #[test]
    fn dua_jam_pilihan_yang_bentrok_tidak_saling_menggeser() {
        let mut wanted = [task(1, 60, None), task(2, 60, None)];
        for task in &mut wanted {
            task.fixed_start = Some(at("23T09:00"));
        }
        let mut planner = planner(
            wanted.to_vec(),
            vec![block(1, "23T09:00", 60, BlockStatus::Planned)],
            "23T08:00",
        );
        let id = Uuid::from_u128(2);
        assert!(matches!(
            planner.fill()[&id],
            Err(Problem::Conflict { movable: false, .. })
        ));
        assert_eq!(planner.choices(id), [Choice::AnyTime]);
    }

    #[test]
    fn mulai_besok_dan_selesai_paling_lambat_tiga_hari_sebelum_deadline() {
        let place = |due, now| {
            let mut planner = planner(vec![task(1, 60, due)], Vec::new(), now);
            planner.fill();
            start(&planner, 1)
        };
        assert_eq!(place(None, "21T08:00"), "22T09:00");
        assert_eq!(place(Some("25T23:59"), "21T08:00"), "22T09:00");
        assert_eq!(place(Some("24T23:59"), "21T08:00"), "21T09:00");
        assert_eq!(place(Some("21T23:59"), "21T08:00"), "21T09:00");
        assert_eq!(place(Some("20T23:59"), "21T08:00"), "21T09:00");
    }

    #[test]
    fn hari_sebelum_h3_penuh_memakai_hari_ini_lebih_dulu() {
        let mut fixed = task(1, 180, None);
        fixed.fixed_start = Some(at("22T09:00"));
        let mut planner = planner(
            vec![fixed, task(2, 60, Some("25T23:59"))],
            vec![block(1, "22T09:00", 180, BlockStatus::Planned)],
            "21T08:00",
        );
        planner.fill();
        assert_eq!(start(&planner, 2), "21T09:00");
    }

    #[test]
    fn tugas_baru_yang_ikut_tergeser_dilaporkan_di_jam_akhirnya() {
        let mut wanted = task(3, 180, None);
        wanted.priority = 1;
        let mut planner = planner(
            vec![wanted, task(2, 60, Some("22T17:00"))],
            vec![block(3, "22T09:00", 180, BlockStatus::Planned)],
            "22T08:00",
        );
        planner.release(Uuid::from_u128(3));
        let results = planner.fill();
        for id in [2, 3] {
            let id = Uuid::from_u128(id);
            let placement = results[&id].as_ref().unwrap();
            assert_eq!(planner.starts_at(id), Some(placement.spans[0].starts_at));
        }
        assert!(planner.shifted().is_empty());
    }

    #[test]
    fn lewat_deadline_baru_disebut_setelah_deadline() {
        let mut late = block(1, "27T15:00", 60, BlockStatus::Planned);
        late.due_at = Some(at("27T23:59"));
        late.miss_count = 3;
        for now in ["27T00:00", "27T12:00", "27T23:58"] {
            assert!(!is_overdue(&late, wib(at(now))));
        }
        assert!(is_overdue(&late, wib(at("28T00:00"))));
        late.status = BlockStatus::Done;
        assert!(!is_overdue(&late, wib(at("28T00:00"))));
    }

    #[test]
    fn kegiatan_bertanggal_ditempatkan_di_harinya() {
        let mut event = task(1, 60, Some("29T23:59"));
        event.starts_on = Some("2026-12-29".parse().unwrap());
        let mut begins = task(2, 60, None);
        begins.starts_on = Some("2026-12-28".parse().unwrap());
        let mut planner = planner(vec![event, begins], Vec::new(), "21T08:00");
        planner.fill();
        assert_eq!(start(&planner, 1), "29T09:00");
        assert_eq!(start(&planner, 2), "28T09:00");
    }

    #[test]
    fn jam_di_luar_aktif_dilepas_lalu_dicarikan_di_hari_yang_sama() {
        let mut meeting = task(1, 60, None);
        meeting.fixed_start = Some(at("24T06:00"));
        let mut planner = planner(
            vec![meeting],
            vec![block(1, "24T06:00", 60, BlockStatus::Planned)],
            "22T08:00",
        );
        planner.release_outside();
        let id = Uuid::from_u128(1);
        assert!(matches!(planner.fill()[&id], Err(Problem::Outside { .. })));
        assert_eq!(planner.choices(id), [Choice::AnyTime]);
        planner.arrange(id, Choice::AnyTime).unwrap();
        assert_eq!(start(&planner, 1), "24T09:00");
    }

    #[test]
    fn tunda_mencari_celah_setelah_tiga_puluh_menit() {
        let current = block(1, "23T09:00", 60, BlockStatus::Planned);
        let planner = planner(
            vec![task(1, 60, None), task(2, 60, None)],
            vec![
                current.clone(),
                block(2, "23T10:10", 60, BlockStatus::Planned),
            ],
            "23T09:02",
        );
        let moved = planner.later(&current).unwrap();
        assert_eq!(wib(moved.starts_at).format("%H:%M").to_string(), "11:20");
    }

    #[test]
    fn ringkasan_menyembunyikan_yang_terlewat() {
        let planner = planner(
            vec![task(1, 60, None), task(2, 60, None), task(3, 60, None)],
            vec![
                block(1, "23T09:00", 60, BlockStatus::Planned),
                block(2, "23T11:00", 60, BlockStatus::Planned),
                block(3, "23T13:00", 60, BlockStatus::Planned),
            ],
            "23T11:30",
        );
        let overview = planner.overview();
        assert_eq!(overview.current.unwrap().title, "T2");
        assert_eq!(overview.next.len(), 1);
        assert_eq!(overview.next[0].title, "T3");
    }

    #[test]
    fn yang_sedang_dikerjakan_didahulukan() {
        let planner = planner(
            vec![task(1, 60, None), task(2, 60, None)],
            vec![
                block(1, "23T09:00", 60, BlockStatus::InProgress),
                block(2, "23T11:00", 60, BlockStatus::Planned),
            ],
            "23T11:30",
        );
        let overview = planner.overview();
        assert_eq!(overview.current.unwrap().title, "T1");
        assert_eq!(overview.next[0].title, "T2");
    }

    #[test]
    fn hari_ini_kosong_menampilkan_jadwal_terdekat() {
        let planner = planner(
            vec![task(1, 60, None)],
            vec![block(1, "25T09:00", 60, BlockStatus::Planned)],
            "23T18:00",
        );
        let overview = planner.overview();
        assert!(overview.current.is_none());
        assert_eq!(overview.next.len(), 1);
    }
}
