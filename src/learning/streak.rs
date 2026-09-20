//! Streak rules. Pure functions, no I/O. Dates are UTC calendar days.
//!
//! ```text
//! today == last_activity          -> unchanged
//! today == last_activity + 1 day  -> current + 1
//! otherwise (gap / first ever)    -> current = 1
//! longest = max(longest, current)
//! ```

use chrono::{Duration, NaiveDate};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StreakState {
    pub current: i32,
    pub longest: i32,
    pub last_activity: Option<NaiveDate>,
}

/// Record that the learner completed learning activity on `today`.
pub fn record_activity(state: StreakState, today: NaiveDate) -> StreakState {
    let current = match state.last_activity {
        // Same day (or a clock that went backwards): nothing to change.
        Some(last) if today <= last => return state,
        Some(last) if today == last + Duration::days(1) => state.current + 1,
        _ => 1,
    };
    StreakState { current, longest: state.longest.max(current), last_activity: Some(today) }
}

/// The streak to *display* on `today`. A streak that wasn't continued yesterday or
/// today is already broken, even though the stored row only changes on next activity.
pub fn effective_current(state: StreakState, today: NaiveDate) -> i32 {
    match state.last_activity {
        Some(last) if last >= today - Duration::days(1) => state.current,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn first_activity_starts_streak() {
        let s = record_activity(StreakState::default(), d(2026, 9, 1));
        assert_eq!((s.current, s.longest), (1, 1));
    }

    #[test]
    fn same_day_does_nothing() {
        let s1 = record_activity(StreakState::default(), d(2026, 9, 1));
        let s2 = record_activity(s1, d(2026, 9, 1));
        assert_eq!(s1, s2);
    }

    #[test]
    fn consecutive_days_extend() {
        let mut s = StreakState::default();
        for day in 1..=5 {
            s = record_activity(s, d(2026, 9, day));
        }
        assert_eq!((s.current, s.longest), (5, 5));
    }

    #[test]
    fn gap_resets_but_keeps_longest() {
        let mut s = StreakState::default();
        for day in 1..=4 {
            s = record_activity(s, d(2026, 9, day));
        }
        s = record_activity(s, d(2026, 9, 10));
        assert_eq!((s.current, s.longest), (1, 4));
    }

    #[test]
    fn month_boundary_counts_as_consecutive() {
        let s = record_activity(StreakState::default(), d(2026, 8, 31));
        let s = record_activity(s, d(2026, 9, 1));
        assert_eq!(s.current, 2);
    }

    #[test]
    fn backwards_clock_is_ignored() {
        let s = record_activity(StreakState::default(), d(2026, 9, 5));
        let s2 = record_activity(s, d(2026, 9, 3));
        assert_eq!(s, s2);
    }

    #[test]
    fn effective_streak_expires() {
        let s = StreakState { current: 6, longest: 9, last_activity: Some(d(2026, 9, 10)) };
        assert_eq!(effective_current(s, d(2026, 9, 10)), 6); // today
        assert_eq!(effective_current(s, d(2026, 9, 11)), 6); // yesterday: still alive
        assert_eq!(effective_current(s, d(2026, 9, 12)), 0); // missed a day
        assert_eq!(effective_current(StreakState::default(), d(2026, 9, 12)), 0);
    }
}
