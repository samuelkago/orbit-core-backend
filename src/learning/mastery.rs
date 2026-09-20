//! Mastery update rule. Pure functions, no I/O.
//!
//! An exponentially-weighted moving average keeps one lucky/unlucky quiz from
//! swinging mastery wildly:
//!
//! ```text
//! new = old * 0.7 + latest * 0.3
//! ```
//!
//! First observation for a concept: there is no history to blend with, so mastery
//! is seeded with the latest result (a documented deviation from "old = 0", which
//! would cap a first perfect quiz at 30%).

pub const WEIGHT_HISTORY: f64 = 0.7;
pub const WEIGHT_LATEST: f64 = 0.3;

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// `previous`/`latest` are percentages in 0..=100. Result is clamped and rounded to 2dp.
pub fn update(previous: Option<f64>, latest: f64) -> f64 {
    let latest = latest.clamp(0.0, 100.0);
    let next = match previous {
        Some(old) => old * WEIGHT_HISTORY + latest * WEIGHT_LATEST,
        None => latest,
    };
    round2(next.clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_example_60_then_80_is_66() {
        assert_eq!(update(Some(60.0), 80.0), 66.0);
    }

    #[test]
    fn first_observation_seeds_with_latest() {
        assert_eq!(update(None, 80.0), 80.0);
    }

    #[test]
    fn stays_within_bounds() {
        assert_eq!(update(Some(100.0), 100.0), 100.0);
        assert_eq!(update(Some(0.0), 0.0), 0.0);
        assert_eq!(update(Some(50.0), 250.0), 65.0); // latest clamped to 100
    }

    #[test]
    fn moves_toward_latest_but_dampened() {
        let next = update(Some(50.0), 100.0);
        assert!(next > 50.0 && next < 100.0);
        assert_eq!(next, 65.0);
    }
}
