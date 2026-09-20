//! XP -> level mapping. Pure functions, no I/O.
//!
//! Thresholds are the cumulative XP needed to *reach* each level (level 1 = 0 XP).
//! Beyond the table, each further level costs a flat `STEP_BEYOND_TABLE` XP.
//! When designers want to tune this without a deploy, move it to a DB table.

use serde::{Deserialize, Serialize};

const THRESHOLDS: [i64; 10] = [0, 100, 250, 500, 850, 1_300, 1_850, 2_500, 3_250, 4_100];
const STEP_BEYOND_TABLE: i64 = 1_000;

/// Cumulative XP required to reach `level` (levels start at 1).
pub fn xp_required_for_level(level: i32) -> i64 {
    let level = level.max(1) as usize;
    if level <= THRESHOLDS.len() {
        THRESHOLDS[level - 1]
    } else {
        THRESHOLDS[THRESHOLDS.len() - 1] + (level - THRESHOLDS.len()) as i64 * STEP_BEYOND_TABLE
    }
}

pub fn level_for_xp(total_xp: i64) -> i32 {
    let xp = total_xp.max(0);
    let mut level = 1;
    while xp >= xp_required_for_level(level + 1) {
        level += 1;
    }
    level
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LevelProgress {
    pub level: i32,
    pub total_xp: i64,
    /// XP at which the current level started.
    pub current_level_xp: i64,
    /// XP at which the next level starts.
    pub next_level_xp: i64,
    pub xp_into_level: i64,
    pub xp_to_next_level: i64,
    /// 0..=100
    pub progress_percent: f64,
}

pub fn progress(total_xp: i64) -> LevelProgress {
    let total_xp = total_xp.max(0);
    let level = level_for_xp(total_xp);
    let current = xp_required_for_level(level);
    let next = xp_required_for_level(level + 1);
    let span = (next - current).max(1);
    let into = total_xp - current;
    LevelProgress {
        level,
        total_xp,
        current_level_xp: current,
        next_level_xp: next,
        xp_into_level: into,
        xp_to_next_level: next - total_xp,
        progress_percent: ((into as f64 / span as f64) * 10_000.0).round() / 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries() {
        assert_eq!(level_for_xp(0), 1);
        assert_eq!(level_for_xp(99), 1);
        assert_eq!(level_for_xp(100), 2);
        assert_eq!(level_for_xp(249), 2);
        assert_eq!(level_for_xp(250), 3);
        assert_eq!(level_for_xp(849), 4);
        assert_eq!(level_for_xp(850), 5);
        assert_eq!(level_for_xp(4_100), 10);
    }

    #[test]
    fn beyond_table_is_linear() {
        assert_eq!(xp_required_for_level(11), 5_100);
        assert_eq!(level_for_xp(5_099), 10);
        assert_eq!(level_for_xp(5_100), 11);
        assert_eq!(level_for_xp(7_100), 13);
    }

    #[test]
    fn negative_xp_is_level_one() {
        assert_eq!(level_for_xp(-50), 1);
    }

    #[test]
    fn progress_matches_dashboard_example() {
        // Doc example: level 4, 620 XP, next level at 850.
        let p = progress(620);
        assert_eq!(p.level, 4);
        assert_eq!(p.current_level_xp, 500);
        assert_eq!(p.next_level_xp, 850);
        assert_eq!(p.xp_into_level, 120);
        assert_eq!(p.xp_to_next_level, 230);
        assert!((p.progress_percent - 34.29).abs() < 0.01);
    }

    #[test]
    fn thresholds_are_monotonic() {
        for l in 1..30 {
            assert!(xp_required_for_level(l + 1) > xp_required_for_level(l));
        }
    }
}
