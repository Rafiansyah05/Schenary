use chrono::{DateTime, Datelike, Timelike, Utc};
use serde::Deserialize;

const HIT_USD: f64 = 0.003;
const MISS_USD: f64 = 0.15;
const OUTPUT_USD: f64 = 0.60;
const PER_TOKENS: f64 = 1_000_000.0;
const WARN_AT: f64 = 0.75;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct Usage {
    #[serde(rename = "prompt_cache_hit_tokens", default)]
    pub cache_hit: i32,
    #[serde(rename = "prompt_cache_miss_tokens", default)]
    pub cache_miss: i32,
    #[serde(rename = "completion_tokens", default)]
    pub output: i32,
}

pub fn is_peak(at: DateTime<Utc>) -> bool {
    let weekday = at.weekday().num_days_from_monday() < 5;
    weekday && matches!(at.hour(), 1..4 | 6..10)
}

pub fn usd(usage: Usage, at: DateTime<Utc>) -> f64 {
    let base = f64::from(usage.cache_hit) * HIT_USD
        + f64::from(usage.cache_miss) * MISS_USD
        + f64::from(usage.output) * OUTPUT_USD;
    let multiplier = if is_peak(at) { 2.0 } else { 1.0 };
    base * multiplier / PER_TOKENS
}

pub fn nearly_spent(spent_usd: f64, balance_usd: f64) -> bool {
    spent_usd >= WARN_AT * (spent_usd + balance_usd)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: &str) -> DateTime<Utc> {
        value.parse().unwrap()
    }

    #[test]
    fn jam_peak_mengikuti_batas_wib() {
        assert!(!is_peak(at("2026-12-23T07:59:59+07:00")));
        assert!(is_peak(at("2026-12-23T08:00:00+07:00")));
        assert!(!is_peak(at("2026-12-23T11:00:00+07:00")));
        assert!(is_peak(at("2026-12-23T13:00:00+07:00")));
        assert!(!is_peak(at("2026-12-23T17:00:00+07:00")));
        assert!(!is_peak(at("2026-12-26T09:00:00+07:00")));
    }

    #[test]
    fn biaya_sesuai_contoh_prd() {
        let usage = Usage {
            cache_hit: 800,
            cache_miss: 500,
            output: 150,
        };
        let off_peak = usd(usage, at("2026-12-23T20:00:00+07:00"));
        let peak = usd(usage, at("2026-12-23T09:00:00+07:00"));
        assert!((off_peak - 0.000_167_4).abs() < 1e-9);
        assert!((peak - off_peak * 2.0).abs() < 1e-12);
    }

    #[test]
    fn peringatan_mulai_di_75_persen_saldo() {
        assert!(!nearly_spent(0.0, 2.0));
        assert!(!nearly_spent(1.49, 0.51));
        assert!(nearly_spent(1.5, 0.5));
        assert!(nearly_spent(0.0, 0.0));
        assert!(!nearly_spent(1.5, 2.5));
    }
}
