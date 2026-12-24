use std::collections::BTreeSet;

use chrono::{DateTime, Days, Duration, Utc};

use super::{
    planner::GRACE_MINUTES,
    settings::Quiet,
    time::{from_wib, wib},
};

const LEAD_MINUTES: i64 = 10;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Slot {
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub miss_count: i32,
    pub due_at: Option<DateTime<Utc>>,
    pub reminded: bool,
}

impl Slot {
    pub fn level(&self) -> i16 {
        let urgent = self
            .due_at
            .is_some_and(|due| due - self.starts_at < Duration::hours(24));
        match self.miss_count {
            _ if urgent => 3,
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 3,
        }
    }

    pub fn times(&self, quiet: &Quiet, now: DateTime<Utc>) -> BTreeSet<DateTime<Utc>> {
        let mut offsets: Vec<i64> = match self.level() {
            0 => vec![-LEAD_MINUTES],
            1 => vec![-LEAD_MINUTES, 0],
            2 => vec![-LEAD_MINUTES, 0, 15, 30, 45, 60],
            _ => (0..10).map(|step| step * 5 - LEAD_MINUTES).collect(),
        };
        if !self.reminded && self.starts_at - Duration::minutes(LEAD_MINUTES) <= now {
            offsets.push(0);
        }
        let until = self.ends_at + Duration::minutes(GRACE_MINUTES);
        offsets
            .into_iter()
            .map(|minutes| after_quiet(quiet, self.starts_at + Duration::minutes(minutes)))
            .filter(|at| *at > now && *at < until)
            .collect()
    }
}

pub fn is_quiet(quiet: &Quiet, at: DateTime<Utc>) -> bool {
    let time = wib(at).time();
    quiet.enabled
        && if quiet.start <= quiet.end {
            (quiet.start..quiet.end).contains(&time)
        } else {
            time >= quiet.start || time < quiet.end
        }
}

fn after_quiet(quiet: &Quiet, at: DateTime<Utc>) -> DateTime<Utc> {
    if !is_quiet(quiet, at) {
        return at;
    }
    let local = wib(at);
    let tomorrow = u64::from(local.time() >= quiet.end);
    local
        .date_naive()
        .checked_add_days(Days::new(tomorrow))
        .map_or(at, |day| from_wib(day, quiet.end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: &str) -> DateTime<Utc> {
        format!("2026-12-{value}:00+07:00").parse().unwrap()
    }

    fn slot(start: &str, minutes: i64, miss_count: i32) -> Slot {
        Slot {
            starts_at: at(start),
            ends_at: at(start) + Duration::minutes(minutes),
            miss_count,
            due_at: None,
            reminded: false,
        }
    }

    fn times(slot: &Slot, now: &str) -> Vec<String> {
        slot.times(&Quiet::default(), at(now))
            .into_iter()
            .map(|at| wib(at).format("%H:%M").to_string())
            .collect()
    }

    #[test]
    fn makin_sering_terlewat_makin_gencar() {
        let list = |misses| times(&slot("23T15:00", 120, misses), "23T09:00");
        assert_eq!(list(0), ["14:50"]);
        assert_eq!(list(1), ["14:50", "15:00"]);
        assert_eq!(
            list(2),
            ["14:50", "15:00", "15:15", "15:30", "15:45", "16:00"]
        );
        assert_eq!(list(3).len(), 10);
        assert_eq!(list(9)[..3], ["14:50", "14:55", "15:00"]);
    }

    #[test]
    fn deadline_kurang_dari_sehari_langsung_level_tiga() {
        let mut slot = slot("23T15:00", 60, 0);
        slot.due_at = Some(at("24T14:59"));
        assert_eq!(slot.level(), 3);
        slot.due_at = Some(at("24T15:00"));
        assert_eq!(slot.level(), 0);
    }

    #[test]
    fn berhenti_begitu_jadwal_dianggap_terlewat() {
        assert_eq!(
            times(&slot("23T15:00", 20, 2), "23T09:00"),
            ["14:50", "15:00", "15:15", "15:30"]
        );
    }

    #[test]
    fn dibuat_mepet_tetap_diingatkan_saat_mulai_sekali() {
        let mut slot = slot("23T15:00", 60, 0);
        assert_eq!(times(&slot, "23T14:55"), ["15:00"]);
        slot.reminded = true;
        assert!(times(&slot, "23T14:55").is_empty());
    }

    #[test]
    fn jam_tenang_menunda_sampai_pagi() {
        assert_eq!(times(&slot("24T06:05", 60, 0), "23T20:00"), ["06:00"]);
        assert!(times(&slot("23T23:30", 60, 1), "23T20:00").is_empty());
        assert_eq!(times(&slot("23T23:00", 30, 1), "23T20:00"), ["22:50"]);
        let off = Quiet {
            enabled: false,
            ..Quiet::default()
        };
        assert_eq!(slot("23T23:30", 60, 1).times(&off, at("23T20:00")).len(), 2);
    }
}
