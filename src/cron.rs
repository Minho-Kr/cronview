//! Cron expression parser: 5-field, 6-field (seconds first), macros, names,
//! ranges, steps, lists, `L` (last day), `L-n`, `<dow>L` and `<dow>#n`.

use chrono::{Datelike, NaiveDate};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Second,
    Minute,
    Hour,
    Dom,
    Month,
    Dow,
}

impl Kind {
    /// Inclusive bounds accepted while parsing (day-of-week accepts 7 for Sunday).
    pub fn bounds(self) -> (u32, u32) {
        match self {
            Kind::Second | Kind::Minute => (0, 59),
            Kind::Hour => (0, 23),
            Kind::Dom => (1, 31),
            Kind::Month => (1, 12),
            Kind::Dow => (0, 7),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Second => "second",
            Kind::Minute => "minute",
            Kind::Hour => "hour",
            Kind::Dom => "day-of-month",
            Kind::Month => "month",
            Kind::Dow => "day-of-week",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// `*` or `?`
    Any,
    Value(u32),
    /// `a-b` (day-of-week ranges may wrap, e.g. FRI-MON)
    Range(u32, u32),
    /// `*/n`, `a/n`, `a-b/n`
    Step { start: u32, end: u32, step: u32, from_any: bool },
    /// `L` (offset 0) or `L-n` in day-of-month
    LastDay(u32),
    /// `5#3` = third Friday
    NthWeekday(u32, u32),
    /// `5L` = last Friday of the month
    LastWeekday(u32),
}

#[derive(Debug, Clone)]
pub struct Field {
    pub kind: Kind,
    pub raw: String,
    pub items: Vec<Item>,
    /// Bit set of plain values (specials like `L` are not in the mask).
    pub mask: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ParseError {}

fn err<T>(msg: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError(msg.into()))
}

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];
const DOWS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

fn number(kind: Kind, s: &str) -> Result<u32, ParseError> {
    let up = s.to_ascii_uppercase();
    let named = match kind {
        Kind::Month => MONTHS.iter().position(|m| *m == up).map(|i| i as u32 + 1),
        Kind::Dow => DOWS.iter().position(|d| *d == up).map(|i| i as u32),
        _ => None,
    };
    let v = match named {
        Some(v) => v,
        None => s
            .parse::<u32>()
            .map_err(|_| ParseError(format!("invalid {} value '{}'", kind.label(), s)))?,
    };
    let (lo, hi) = kind.bounds();
    if v < lo || v > hi {
        return err(format!("{} value {} is out of range {}-{}", kind.label(), v, lo, hi));
    }
    Ok(v)
}

impl Field {
    pub fn parse(kind: Kind, raw: &str) -> Result<Field, ParseError> {
        if raw.is_empty() {
            return err(format!("empty {} field", kind.label()));
        }
        let mut items = Vec::new();
        for part in raw.split(',') {
            items.push(parse_item(kind, part)?);
        }
        let mut f = Field { kind, raw: raw.to_string(), items, mask: 0 };
        f.mask = f.compute_mask();
        Ok(f)
    }

    fn compute_mask(&self) -> u64 {
        let (lo, hi) = self.kind.bounds();
        let norm = |v: u32| if self.kind == Kind::Dow { v % 7 } else { v };
        let mut m = 0u64;
        for it in &self.items {
            match *it {
                Item::Any => (lo..=hi).for_each(|v| m |= 1 << norm(v)),
                Item::Value(v) => m |= 1 << norm(v),
                Item::Range(a, b) if a <= b => (a..=b).for_each(|v| m |= 1 << norm(v)),
                Item::Range(a, b) => (a..=hi).chain(lo..=b).for_each(|v| m |= 1 << norm(v)),
                Item::Step { start, end, step, .. } => {
                    let mut v = start;
                    while v <= end {
                        m |= 1 << norm(v);
                        v += step;
                    }
                }
                _ => {}
            }
        }
        m
    }

    /// Vixie-cron semantics: a field counts as "unrestricted" when it starts with `*` or `?`.
    pub fn is_star(&self) -> bool {
        self.raw.starts_with('*') || self.raw.starts_with('?')
    }
    pub fn contains(&self, v: u32) -> bool {
        v < 64 && self.mask & (1 << v) != 0
    }
    pub fn values(&self) -> Vec<u32> {
        let (lo, hi) = self.kind.bounds();
        let hi = if self.kind == Kind::Dow { 6 } else { hi };
        (lo..=hi).filter(|v| self.contains(*v)).collect()
    }
    pub fn is_full(&self) -> bool {
        let (lo, hi) = self.kind.bounds();
        let hi = if self.kind == Kind::Dow { 6 } else { hi };
        (lo..=hi).all(|v| self.contains(v)) && !self.has_special()
    }
    pub fn has_special(&self) -> bool {
        self.items.iter().any(|i| {
            matches!(i, Item::LastDay(_) | Item::NthWeekday(..) | Item::LastWeekday(_))
        })
    }
    pub fn single_values(&self) -> Option<Vec<u32>> {
        if self.items.iter().all(|i| matches!(i, Item::Value(_))) {
            Some(self.values())
        } else {
            None
        }
    }
}

fn parse_item(kind: Kind, part: &str) -> Result<Item, ParseError> {
    let (lo, hi) = kind.bounds();
    let up = part.to_ascii_uppercase();
    if part.is_empty() {
        return err(format!("empty list element in {} field", kind.label()));
    }
    if up == "*" || up == "?" {
        if up == "?" && !matches!(kind, Kind::Dom | Kind::Dow) {
            return err(format!("'?' is only allowed in day fields, not {}", kind.label()));
        }
        return Ok(Item::Any);
    }
    if kind == Kind::Dom && up.starts_with('L') {
        if up == "L" {
            return Ok(Item::LastDay(0));
        }
        if let Some(n) = up.strip_prefix("L-") {
            let n: u32 = n.parse().map_err(|_| ParseError(format!("invalid '{}'", part)))?;
            if n > 30 {
                return err(format!("'{}': offset must be 0-30", part));
            }
            return Ok(Item::LastDay(n));
        }
        return err(format!("'{}': 'W' (nearest weekday) is not supported", part));
    }
    if kind == Kind::Dom && up.ends_with('W') {
        return err(format!("'{}': 'W' (nearest weekday) is not supported", part));
    }
    if kind == Kind::Dow {
        if let Some((d, n)) = up.split_once('#') {
            let d = number(kind, d)? % 7;
            let n: u32 = n.parse().map_err(|_| ParseError(format!("invalid '{}'", part)))?;
            if !(1..=5).contains(&n) {
                return err(format!("'{}': the week number after # must be 1-5", part));
            }
            return Ok(Item::NthWeekday(d, n));
        }
        if up.len() > 1 && up.ends_with('L') {
            let d = number(kind, &up[..up.len() - 1])? % 7;
            return Ok(Item::LastWeekday(d));
        }
        if up == "L" {
            return err("'L' alone in day-of-week is ambiguous; use e.g. 5L for the last Friday");
        }
    }
    let (base, step) = match part.split_once('/') {
        Some((b, s)) => {
            let s: u32 = s.parse().map_err(|_| ParseError(format!("invalid step in '{}'", part)))?;
            if s == 0 {
                return err(format!("'{}': step must be at least 1", part));
            }
            if s > hi {
                return err(format!("'{}': step {} is larger than the {} range", part, s, kind.label()));
            }
            (b, Some(s))
        }
        None => (part, None),
    };
    let (start, end, from_any, is_range) = if base == "*" {
        (lo, hi, true, true)
    } else if let Some((a, b)) = base.split_once('-') {
        let (a, b) = (number(kind, a)?, number(kind, b)?);
        if a > b && kind != Kind::Dow {
            return err(format!("'{}': range start {} is after end {}", part, a, b));
        }
        (a, b, false, true)
    } else {
        let v = number(kind, base)?;
        (v, if step.is_some() { hi } else { v }, false, false)
    };
    let hi_eff = if kind == Kind::Dow && from_any { 6 } else { end };
    match step {
        Some(step) => {
            if start > hi_eff {
                return err(format!("'{}': wrapping ranges cannot have a step", part));
            }
            Ok(Item::Step { start, end: hi_eff, step, from_any })
        }
        None if is_range => Ok(Item::Range(start, end)),
        None => Ok(Item::Value(start)),
    }
}

#[derive(Debug, Clone)]
pub struct Cron {
    pub source: String,
    pub seconds: Option<Field>,
    pub minute: Field,
    pub hour: Field,
    pub dom: Field,
    pub month: Field,
    pub dow: Field,
    pub reboot: bool,
}

pub fn expand_macro(m: &str) -> Option<&'static str> {
    Some(match m.to_ascii_lowercase().as_str() {
        "@yearly" | "@annually" => "0 0 1 1 *",
        "@monthly" => "0 0 1 * *",
        "@weekly" => "0 0 * * 0",
        "@daily" | "@midnight" => "0 0 * * *",
        "@hourly" => "0 * * * *",
        "@reboot" => "@reboot",
        _ => return None,
    })
}

impl Cron {
    pub fn parse(src: &str) -> Result<Cron, ParseError> {
        let src = src.trim();
        let mut body = src;
        if src.starts_with('@') {
            body = expand_macro(src).ok_or_else(|| {
                ParseError(format!(
                    "unknown macro '{}' (use @yearly, @monthly, @weekly, @daily, @hourly or @reboot)",
                    src
                ))
            })?;
        }
        if body == "@reboot" {
            let mut c = Cron::parse("* * * * *")?;
            c.source = src.to_string();
            c.reboot = true;
            return Ok(c);
        }
        let parts: Vec<&str> = body.split_whitespace().collect();
        let (sec, rest) = match parts.len() {
            5 => (None, &parts[..]),
            6 => (Some(Field::parse(Kind::Second, parts[0])?), &parts[1..]),
            7 => return err("7 fields: a year field is not supported (use 5 or 6 fields)"),
            n => return err(format!("expected 5 fields (or 6 with seconds), found {}", n)),
        };
        Ok(Cron {
            source: src.to_string(),
            seconds: sec,
            minute: Field::parse(Kind::Minute, rest[0])?,
            hour: Field::parse(Kind::Hour, rest[1])?,
            dom: Field::parse(Kind::Dom, rest[2])?,
            month: Field::parse(Kind::Month, rest[3])?,
            dow: Field::parse(Kind::Dow, rest[4])?,
            reboot: false,
        })
    }

    /// True when both day fields are restricted, so cron runs when EITHER matches.
    pub fn day_or_mode(&self) -> bool {
        !self.dom.is_star() && !self.dow.is_star()
    }

    pub fn dom_matches(&self, d: NaiveDate) -> bool {
        let day = d.day();
        let last = days_in_month(d.year(), d.month());
        self.dom.contains(day)
            || self.dom.items.iter().any(|i| matches!(*i, Item::LastDay(n) if n < last && day == last - n))
    }

    pub fn dow_matches(&self, d: NaiveDate) -> bool {
        let wd = d.weekday().num_days_from_sunday();
        let day = d.day();
        let last = days_in_month(d.year(), d.month());
        self.dow.contains(wd)
            || self.dow.items.iter().any(|i| match *i {
                Item::NthWeekday(w, n) => w == wd && (day - 1) / 7 + 1 == n,
                Item::LastWeekday(w) => w == wd && day + 7 > last,
                _ => false,
            })
    }

    pub fn matches_date(&self, d: NaiveDate) -> bool {
        if !self.month.contains(d.month()) {
            return false;
        }
        if self.day_or_mode() {
            self.dom_matches(d) || self.dow_matches(d)
        } else {
            self.dom_matches(d) && self.dow_matches(d)
        }
    }

    pub fn second_values(&self) -> Vec<u32> {
        self.seconds.as_ref().map(|f| f.values()).unwrap_or_else(|| vec![0])
    }
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}
