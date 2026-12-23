//! Next-fire computation. Minute resolution, no time zones: times are whatever
//! clock the caller supplies (on the device, the local time the user set).

use crate::expr::CronExpr;
use precursor_appkit_core::date::{Date, YearMonth, MAX_YEAR};
use std::fmt;

/// How far ahead to look before concluding an expression never fires. 100 years
/// covers the sparsest legal schedules (a Feb 29 across a skipped leap year,
/// e.g. 2096 to 2104).
pub const SEARCH_YEARS: i32 = 100;

/// A wall-clock minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    pub date: Date,
    pub hour: u8,
    pub minute: u8,
}

impl DateTime {
    pub fn new(date: Date, hour: u8, minute: u8) -> Option<Self> {
        (hour < 24 && minute < 60).then_some(Self { date, hour, minute })
    }

    pub fn ymd_hm(y: i32, mo: u8, d: u8, h: u8, mi: u8) -> Option<Self> { Self::new(Date::new(y, mo, d)?, h, mi) }

    /// From milliseconds since the epoch as `llio::LocalTime` reports them.
    pub fn from_epoch_ms(ms: u64) -> Self {
        let minutes_of_day = (ms / 60_000 % 1440) as u32;
        Self { date: Date::from_epoch_ms(ms), hour: (minutes_of_day / 60) as u8, minute: (minutes_of_day % 60) as u8 }
    }

    /// Parse `YYYY-MM-DD HH:MM` (a `T` between the parts is also accepted).
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let (d, t) = s.split_once([' ', 'T'])?;
        let mut dp = d.split('-');
        let (y, mo, da) = (dp.next()?, dp.next()?, dp.next()?);
        if dp.next().is_some() {
            return None;
        }
        let mut tp = t.trim().split(':');
        let (h, mi) = (tp.next()?, tp.next()?);
        if tp.next().is_some() {
            return None;
        }
        let num = |x: &str| -> Option<u32> {
            (!x.is_empty() && x.len() <= 4 && x.bytes().all(|b| b.is_ascii_digit())).then(|| x.parse().ok()).flatten()
        };
        let date = Date::new(num(y)? as i32, num(mo)? as u8, num(da)? as u8)?;
        Self::new(date, num(h)? as u8, num(mi)? as u8)
    }

    /// The following minute (rolls over day, month, year).
    pub fn plus_minute(self) -> Self {
        if self.minute < 59 {
            Self { minute: self.minute + 1, ..self }
        } else if self.hour < 23 {
            Self { hour: self.hour + 1, minute: 0, ..self }
        } else {
            Self { date: self.date.add_days(1), hour: 0, minute: 0 }
        }
    }

    /// `Mon 2027-01-18 09:00`: a schedule is easier to check with the weekday.
    pub fn with_weekday(&self) -> String { format!("{} {self}", crate::describe::day(self.cron_weekday())) }

    /// Rough time from `earlier` to this: `in 3 min`, `in 2 h 14 min`, `in 9 days`.
    pub fn wait_from(&self, earlier: DateTime) -> String {
        let min = |t: &DateTime| t.date.to_days() * 1440 + t.hour as i64 * 60 + t.minute as i64;
        let m = (min(self) - min(&earlier)).max(0);
        match m {
            0..=59 => format!("in {m} min"),
            60..=1439 if m % 60 == 0 => format!("in {} h", m / 60),
            60..=1439 => format!("in {} h {} min", m / 60, m % 60),
            1440..=10079 => {
                let (d, h) = (m / 1440, m % 1440 / 60);
                format!("in {d} day{} {h} h", if d == 1 { "" } else { "s" })
            }
            _ => format!("in {} days", m / 1440),
        }
    }

    /// Weekday as cron numbers it: 0 = Sunday … 6 = Saturday.
    pub fn cron_weekday(&self) -> u8 { (self.date.weekday() + 1) % 7 }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:02}:{:02}", self.date, self.hour, self.minute)
    }
}

impl CronExpr {
    /// Does `date` satisfy the day fields? Vixie rule: when both day-of-month
    /// and day-of-week are restricted (neither starts with `*`) a day matches if
    /// EITHER does; otherwise both must match.
    pub fn day_matches(&self, date: Date) -> bool {
        let dom = self.dom.contains(date.day);
        let wd = (date.weekday() + 1) % 7;
        let dow = self.dow.contains(wd);
        if self.dom.star || self.dow.star {
            dom && dow
        } else {
            dom || dow
        }
    }

    /// The days of a month it fires on: bit 1 for the 1st.
    pub fn days_in(&self, month: YearMonth) -> u32 {
        if !self.month.contains(month.month) {
            return 0;
        }
        (1..=month.days()).filter(|&day| self.day_matches(Date { day, ..month.first_day() })).fold(0, |bits, day| bits | 1 << day)
    }

    /// Does this expression fire at exactly `t`?
    pub fn fires_at(&self, t: DateTime) -> bool {
        self.minute.contains(t.minute)
            && self.hour.contains(t.hour)
            && self.month.contains(t.date.month)
            && self.day_matches(t.date)
    }

    /// The first fire time strictly after `after`, or `None` if none exists
    /// within [`SEARCH_YEARS`] (for example `0 0 31 2 *`).
    pub fn next_after(&self, after: DateTime) -> Option<DateTime> {
        let start = after.plus_minute();
        if start <= after {
            return None; // already at the last supported minute
        }
        let limit = (after.date.year + SEARCH_YEARS).min(MAX_YEAR);
        let mut date = start.date;
        let (mut lo_h, mut lo_m) = (start.hour, start.minute);
        loop {
            if date.year > limit {
                return None;
            }
            let next_date = if !self.month.contains(date.month) {
                YearMonth { year: date.year, month: date.month }.next().first_day()
            } else if !self.day_matches(date) {
                date.add_days(1)
            } else if let Some((h, m)) = self.first_time(lo_h, lo_m) {
                return Some(DateTime { date, hour: h, minute: m });
            } else {
                date.add_days(1)
            };
            if next_date <= date {
                return None; // clamped at the last supported day
            }
            date = next_date;
            lo_h = 0;
            lo_m = 0;
        }
    }

    /// Up to `n` successive fire times after `after`.
    pub fn next_n(&self, after: DateTime, n: usize) -> Vec<DateTime> {
        let mut out = Vec::new();
        let mut t = after;
        while out.len() < n {
            match self.next_after(t) {
                Some(next) => {
                    out.push(next);
                    t = next;
                }
                None => break,
            }
        }
        out
    }

    /// Earliest (hour, minute) on a matching day that is `>= (h0, m0)`.
    fn first_time(&self, h0: u8, m0: u8) -> Option<(u8, u8)> {
        let mut h = self.hour.first_from(h0)?;
        loop {
            let from_m = if h == h0 { m0 } else { 0 };
            if let Some(m) = self.minute.first_from(from_m) {
                return Some((h, m));
            }
            h = self.hour.first_from(h + 1)?;
        }
    }
}
