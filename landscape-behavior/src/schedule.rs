use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const MINUTES_PER_DAY: u32 = 24 * 60;
pub const MINUTES_PER_WEEK: u32 = 7 * MINUTES_PER_DAY;

/// 周计划的一天；`index()` 与 `minute_of_week / 1440` 对齐（周一 = 0）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Weekday {
    pub fn index(self) -> u32 {
        match self {
            Weekday::Mon => 0,
            Weekday::Tue => 1,
            Weekday::Wed => 2,
            Weekday::Thu => 3,
            Weekday::Fri => 4,
            Weekday::Sat => 5,
            Weekday::Sun => 6,
        }
    }

    pub fn from_index(index: u32) -> Option<Self> {
        match index % 7 {
            0 => Some(Weekday::Mon),
            1 => Some(Weekday::Tue),
            2 => Some(Weekday::Wed),
            3 => Some(Weekday::Thu),
            4 => Some(Weekday::Fri),
            5 => Some(Weekday::Sat),
            _ => Some(Weekday::Sun),
        }
    }
}

/// 一个周计划时间段：`days` 里的每一天，`[start_minute, end_minute)` 生效。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScheduleWindow {
    #[serde(default)]
    pub days: Vec<Weekday>,
    pub start_minute: u16,
    pub end_minute: u16,
}

impl ScheduleWindow {
    pub fn matches(&self, minute_of_week: u32) -> bool {
        let day_index = minute_of_week / MINUTES_PER_DAY;
        let minute = minute_of_week % MINUTES_PER_DAY;
        let Some(day) = Weekday::from_index(day_index) else {
            return false;
        };
        self.days.contains(&day)
            && (self.start_minute as u32) <= minute
            && minute < (self.end_minute as u32)
    }
}

pub fn parse_hhmm(text: &str) -> Option<u16> {
    let (hour, minute) = text.split_once(':')?;
    let hour: u16 = hour.trim().parse().ok()?;
    let minute: u16 = minute.trim().parse().ok()?;
    if hour >= 24 || minute >= 60 {
        return None;
    }
    Some(hour * 60 + minute)
}

pub fn format_hhmm(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub fn validate_schedule(windows: &[ScheduleWindow]) -> Result<(), String> {
    for window in windows {
        if window.days.is_empty() {
            return Err("schedule window must select at least one weekday".into());
        }
        if window.start_minute >= window.end_minute || window.end_minute > 1440 {
            return Err(format!(
                "schedule window range {}..{} is invalid",
                window.start_minute, window.end_minute
            ));
        }
    }
    Ok(())
}

/// 空计划 = 全天生效。否则任一时间段命中即生效。
pub fn schedule_matches(windows: &[ScheduleWindow], minute_of_week: u32) -> bool {
    if windows.is_empty() {
        return true;
    }
    windows.iter().any(|window| window.matches(minute_of_week % MINUTES_PER_WEEK))
}

/// 从 `minute_of_week` 起，下一次生效集合发生变化的分钟数（相对偏移）。
pub fn next_schedule_boundary(windows: &[ScheduleWindow], minute_of_week: u32) -> Option<u32> {
    if windows.is_empty() {
        return None;
    }
    let now = minute_of_week % MINUTES_PER_WEEK;
    let current = schedule_matches(windows, now);
    for step in 1..=MINUTES_PER_WEEK {
        let probe = (now + step) % MINUTES_PER_WEEK;
        if schedule_matches(windows, probe) != current {
            return Some(step);
        }
    }
    None
}

/// 在 `minute_of_week` 这一刻，哪些规则在生效集合里。
pub fn effective_rule_ids(
    rules: &[(String, Vec<ScheduleWindow>)],
    minute_of_week: u32,
) -> BTreeSet<String> {
    rules
        .iter()
        .filter(|(_, windows)| schedule_matches(windows, minute_of_week))
        .map(|(id, _)| id.clone())
        .collect()
}

/// `schedule_boundary` 到达时只重写生效集合有变化的条目（对称差）。
pub fn changed_effective_ids(prev: &BTreeSet<String>, next: &BTreeSet<String>) -> Vec<String> {
    prev.symmetric_difference(next).cloned().collect()
}

/// `valid_until` 过期按未命中处理并计数告警。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ValidUntilCounter {
    pub expired_hits: u64,
}

impl ValidUntilCounter {
    /// 返回该条目是否仍然有效；过期则计数 +1 并返回 false（永不命中）。
    pub fn observe(&mut self, valid_until: Option<f64>, now_ms: f64) -> bool {
        match valid_until {
            Some(until) if now_ms >= until => {
                self.expired_hits += 1;
                false
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(days: Vec<Weekday>, start: u16, end: u16) -> ScheduleWindow {
        ScheduleWindow { days, start_minute: start, end_minute: end }
    }

    fn at(day: Weekday, hh: u16, mm: u16) -> u32 {
        day.index() * MINUTES_PER_DAY + (hh as u32) * 60 + mm as u32
    }

    #[test]
    fn weekly_schedule_matches_configured_day_and_time() {
        let windows = vec![window(vec![Weekday::Mon], 8 * 60, 18 * 60)];
        assert!(schedule_matches(&windows, at(Weekday::Mon, 8, 0)));
        assert!(schedule_matches(&windows, at(Weekday::Mon, 17, 59)));
        assert!(!schedule_matches(&windows, at(Weekday::Mon, 18, 0)));
        assert!(!schedule_matches(&windows, at(Weekday::Tue, 9, 0)));
        assert!(schedule_matches(&[], at(Weekday::Tue, 9, 0)));
    }

    #[test]
    fn next_schedule_boundary_uses_the_supplied_fake_clock() {
        let windows = vec![window(vec![Weekday::Mon], 8 * 60, 18 * 60)];
        assert_eq!(next_schedule_boundary(&windows, at(Weekday::Mon, 7, 59)), Some(1));
        assert_eq!(
            next_schedule_boundary(&windows, at(Weekday::Mon, 18, 0)),
            Some(6 * 1440 + 14 * 60)
        );
        assert_eq!(next_schedule_boundary(&[], 0), None);
    }

    #[test]
    fn recompile_only_rewrites_changed_effective_set() {
        let rules = vec![
            ("always".to_string(), vec![]),
            ("monday_office".to_string(), vec![window(vec![Weekday::Mon], 8 * 60, 18 * 60)]),
            ("weekend".to_string(), vec![window(vec![Weekday::Sat, Weekday::Sun], 0, 1440)]),
        ];
        let before = effective_rule_ids(&rules, at(Weekday::Mon, 7, 59));
        let after = effective_rule_ids(&rules, at(Weekday::Mon, 8, 0));
        assert_eq!(before, BTreeSet::from(["always".to_string()]));
        assert_eq!(after, BTreeSet::from(["always".to_string(), "monday_office".to_string()]));
        assert_eq!(changed_effective_ids(&before, &after), vec!["monday_office".to_string()]);
    }

    #[test]
    fn valid_until_expiry_is_a_miss_and_counts_warning() {
        let mut counter = ValidUntilCounter::default();
        assert!(counter.observe(Some(1_000.0), 999.0));
        assert!(!counter.observe(Some(1_000.0), 1_000.0));
        assert!(!counter.observe(Some(1_000.0), 1_001.0));
        assert_eq!(counter.expired_hits, 2);
        assert!(counter.observe(None, 1_001.0));
    }

    #[test]
    fn hhmm_conversion_roundtrip() {
        assert_eq!(parse_hhmm("08:00"), Some(480));
        assert_eq!(parse_hhmm("18:30"), Some(1110));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(format_hhmm(480), "08:00");
        assert!(validate_schedule(&[window(vec![Weekday::Mon], 8 * 60, 8 * 60)]).is_err());
    }
}
