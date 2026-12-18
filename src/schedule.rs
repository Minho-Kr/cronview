//! Turning a parsed cron expression into real instants in a time zone,
//! including what happens around daylight-saving transitions.

use crate::cron::Cron;
use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DstNote {
    /// The local time occurs twice (clocks go back); this is the first one.
    AmbiguousFirst,
    /// Second occurrence of a repeated local time (only for jobs whose hour is `*`).
    Repeated,
}

#[derive(Debug, Clone)]
pub struct Firing {
    pub at: DateTime<Tz>,
    pub note: Option<DstNote>,
}

/// What a local wall-clock time maps to in a zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalKind {
    Normal,
    /// Does not exist (clocks jump forward): cron skips it.
    Gap,
    /// Exists twice (clocks go back).
    Twice,
}

pub fn classify(tz: &Tz, t: NaiveDateTime) -> LocalKind {
    match tz.from_local_datetime(&t) {
        LocalResult::Single(_) => LocalKind::Normal,
        LocalResult::None => LocalKind::Gap,
        LocalResult::Ambiguous(..) => LocalKind::Twice,
    }
}

/// All wall-clock times on `date` that the expression selects (ignores time zones).
pub fn local_times(c: &Cron, date: NaiveDate) -> Vec<NaiveDateTime> {
    let mut out = Vec::new();
    if c.reboot || !c.matches_date(date) {
        return out;
    }
    let secs = c.second_values();
    for h in c.hour.values() {
        for m in c.minute.values() {
            for &s in &secs {
                if let Some(t) = date.and_hms_opt(h, m, s) {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// Real firings on a local date, sorted by instant. Times inside a DST gap are
/// skipped. A repeated local time fires once (the first occurrence), except
/// for jobs whose hour field is `*`, which also fire in the repeated hour.
pub fn day_firings(c: &Cron, tz: &Tz, date: NaiveDate) -> Vec<Firing> {
    let every_hour = c.hour.is_full();
    let mut out = Vec::new();
    for t in local_times(c, date) {
        match tz.from_local_datetime(&t) {
            LocalResult::Single(at) => out.push(Firing { at, note: None }),
            LocalResult::Ambiguous(a, b) => {
                let (a, b) = if a < b { (a, b) } else { (b, a) };
                out.push(Firing { at: a, note: Some(DstNote::AmbiguousFirst) });
                if every_hour {
                    out.push(Firing { at: b, note: Some(DstNote::Repeated) });
                }
            }
            LocalResult::None => {}
        }
    }
    out.sort_by_key(|f| f.at);
    out
}

/// Days searched before concluding that an expression never fires (~28 years,
/// long enough for "Feb 29 that is a Monday").
pub const SEARCH_DAYS: i64 = 366 * 28 + 10;

/// The next `n` firings strictly after `after`.
pub fn next_n(c: &Cron, tz: &Tz, after: DateTime<Utc>, n: usize) -> Vec<Firing> {
    let mut out = Vec::new();
    if c.reboot || n == 0 {
        return out;
    }
    let start = after.with_timezone(tz).date_naive() - Duration::days(1);
    for i in 0..SEARCH_DAYS {
        let d = start + Duration::days(i);
        for f in day_firings(c, tz, d) {
            if f.at.with_timezone(&Utc) > after {
                out.push(f);
                if out.len() == n {
                    return out;
                }
            }
        }
    }
    out
}

/// Firings in the half-open instant range [from, to).
pub fn between(c: &Cron, tz: &Tz, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Firing> {
    let mut out = Vec::new();
    if c.reboot {
        return out;
    }
    let mut d = from.with_timezone(tz).date_naive() - Duration::days(1);
    let end = to.with_timezone(tz).date_naive() + Duration::days(1);
    while d <= end {
        for f in day_firings(c, tz, d) {
            let u = f.at.with_timezone(&Utc);
            if u >= from && u < to {
                out.push(f);
            }
        }
        d += Duration::days(1);
    }
    out
}

/// Local dates (in `tz`) on which the UTC offset changes, within [from, from+days).
pub fn transition_dates(tz: &Tz, from: DateTime<Utc>, days: i64) -> Vec<NaiveDate> {
    let mut out = Vec::new();
    let off = |t: DateTime<Utc>| tz.offset_from_utc_datetime(&t.naive_utc()).fix().local_minus_utc();
    let mut t = from;
    for _ in 0..days {
        let n = t + Duration::days(1);
        if off(t) != off(n) {
            // binary search the exact instant, then take its local date
            let (mut lo, mut hi) = (t, n);
            while hi - lo > Duration::minutes(1) {
                let mid = lo + (hi - lo) / 2;
                if off(mid) == off(lo) {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            out.push(hi.with_timezone(tz).date_naive());
        }
        t = n;
    }
    out
}
