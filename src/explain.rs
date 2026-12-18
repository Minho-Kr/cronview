//! Plain-language descriptions of cron expressions (English and Korean).

use crate::cron::{Cron, Field, Item, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ko,
}

const DAY_EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const DAY_KO: [&str; 7] = ["일요일", "월요일", "화요일", "수요일", "목요일", "금요일", "토요일"];
const MON_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
    "November", "December",
];
const ORD_EN: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];
const ORD_KO: [&str; 5] = ["첫째", "둘째", "셋째", "넷째", "다섯째"];

fn join_en(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        _ => format!("{} and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
    }
}

fn name(kind: Kind, v: u32, lang: Lang) -> String {
    match (kind, lang) {
        (Kind::Dow, Lang::En) => DAY_EN[(v % 7) as usize].to_string(),
        (Kind::Dow, Lang::Ko) => DAY_KO[(v % 7) as usize].to_string(),
        (Kind::Month, Lang::En) => MON_EN[(v - 1) as usize].to_string(),
        (Kind::Month, Lang::Ko) => format!("{}월", v),
        (Kind::Hour, _) => format!("{:02}:00", v),
        (Kind::Dom, Lang::Ko) => format!("{}일", v),
        (Kind::Minute, Lang::Ko) => format!("{}분", v),
        (Kind::Second, Lang::Ko) => format!("{}초", v),
        _ => v.to_string(),
    }
}

fn unit_en(kind: Kind, n: u32) -> String {
    let u = match kind {
        Kind::Second => "second",
        Kind::Minute => "minute",
        Kind::Hour => "hour",
        Kind::Dom | Kind::Dow => "day",
        Kind::Month => "month",
    };
    if n == 1 {
        format!("every {}", u)
    } else {
        format!("every {} {}s", n, u)
    }
}

fn unit_ko(kind: Kind, n: u32) -> String {
    let u = match kind {
        Kind::Second => "초",
        Kind::Minute => "분",
        Kind::Hour => "시간",
        Kind::Dom | Kind::Dow => "일",
        Kind::Month => "개월",
    };
    if n == 1 {
        format!("매{}", if kind == Kind::Hour { "시" } else { u })
    } else {
        format!("{}{}마다", n, u)
    }
}

/// Describes one list element of a field.
fn item_en(kind: Kind, it: &Item) -> String {
    let lo = kind.bounds().0;
    let n = |v| name(kind, v, Lang::En);
    match *it {
        Item::Any => unit_en(kind, 1),
        Item::Value(v) => n(v),
        Item::Range(a, b) if kind == Kind::Hour => format!("between {:02}:00 and {:02}:59", a, b),
        Item::Range(a, b) => format!("{} through {}", n(a), n(b)),
        Item::Step { start, end, step, from_any } => {
            let max = if kind == Kind::Dow { 6 } else { kind.bounds().1 };
            let base = unit_en(kind, step);
            if from_any || (start == lo && end >= max) {
                base
            } else if end >= max {
                format!("{} starting at {} {}", base, kind.label(), n(start))
            } else {
                format!("{} from {} through {}", base, n(start), n(end))
            }
        }
        Item::LastDay(0) => "the last day of the month".into(),
        Item::LastDay(k) => format!("{} day(s) before the last day of the month", k),
        Item::NthWeekday(d, k) => format!("the {} {} of the month", ORD_EN[(k - 1) as usize], n(d)),
        Item::LastWeekday(d) => format!("the last {} of the month", n(d)),
    }
}

fn item_ko(kind: Kind, it: &Item) -> String {
    let lo = kind.bounds().0;
    let n = |v| name(kind, v, Lang::Ko);
    let hn = |v: u32| format!("{}시", v);
    match *it {
        Item::Any => unit_ko(kind, 1),
        Item::Value(v) if kind == Kind::Hour => hn(v),
        Item::Value(v) => n(v),
        Item::Range(a, b) if kind == Kind::Hour => format!("{}~{}시 사이", a, b),
        Item::Range(a, b) => format!("{}부터 {}까지", n(a), n(b)),
        Item::Step { start, end, step, from_any } => {
            let max = if kind == Kind::Dow { 6 } else { kind.bounds().1 };
            let base = unit_ko(kind, step);
            let s = |v| if kind == Kind::Hour { hn(v) } else { n(v) };
            if from_any || (start == lo && end >= max) {
                base
            } else if end >= max {
                format!("{}부터 {}", s(start), base)
            } else {
                format!("{}부터 {}까지 {}", s(start), s(end), base)
            }
        }
        Item::LastDay(0) => "매월 마지막 날".into(),
        Item::LastDay(k) => format!("매월 마지막 날 {}일 전", k),
        Item::NthWeekday(d, k) => format!("매월 {} {}", ORD_KO[(k - 1) as usize], n(d)),
        Item::LastWeekday(d) => format!("매월 마지막 {}", n(d)),
    }
}

fn field_en(f: &Field) -> String {
    if let Some(vals) = f.single_values() {
        let names: Vec<String> = vals.iter().map(|v| name(f.kind, *v, Lang::En)).collect();
        return match f.kind {
            Kind::Second => format!("at second{} {}", if vals.len() > 1 { "s" } else { "" }, join_en(&names)),
            Kind::Minute => format!("at minute{} {}", if vals.len() > 1 { "s" } else { "" }, join_en(&names)),
            Kind::Hour => format!("during the {} hour{}", join_en(&names), if vals.len() > 1 { "s" } else { "" }),
            Kind::Dom => format!("on day{} {} of the month", if vals.len() > 1 { "s" } else { "" }, join_en(&names)),
            Kind::Month => format!("in {}", join_en(&names)),
            Kind::Dow => format!("on {}", join_en(&names)),
        };
    }
    let parts: Vec<String> = f.items.iter().map(|i| item_en(f.kind, i)).collect();
    let body = join_en(&parts);
    match f.kind {
        Kind::Dom if f.items.iter().all(|i| matches!(i, Item::Range(..))) => format!("on days {} of the month", body.replace(" through ", "-")),
        Kind::Dom if f.items.iter().all(|i| matches!(i, Item::Step { .. })) => format!("{} of the month", body),
        Kind::Dom | Kind::Dow if !body.starts_with("every") => format!("on {}", body),
        Kind::Month if !body.starts_with("every") => format!("from {}", body.replace(" and ", ", ")),
        _ => body,
    }
}

fn field_ko(f: &Field) -> String {
    if let Some(vals) = f.single_values() {
        let names: Vec<String> = vals
            .iter()
            .map(|v| if f.kind == Kind::Hour { format!("{}시", v) } else { name(f.kind, *v, Lang::Ko) })
            .collect();
        let body = names.join(", ");
        return match f.kind {
            Kind::Dom => format!("매월 {}", body),
            Kind::Minute => format!("{}에", body),
            Kind::Second => format!("{}에", body),
            _ => body,
        };
    }
    let parts: Vec<String> = f.items.iter().map(|i| item_ko(f.kind, i)).collect();
    let body = parts.join(", ");
    match f.kind {
        Kind::Dom if f.items.iter().all(|i| matches!(i, Item::Range(..))) => format!("매월 {}", body),
        _ => body,
    }
}

/// Plain-language description of when the expression runs.
pub fn explain(c: &Cron, lang: Lang) -> String {
    if c.reboot {
        return match lang {
            Lang::En => "Once, when the cron daemon starts (usually at boot).".into(),
            Lang::Ko => "cron 데몬이 시작될 때(보통 부팅 시) 한 번 실행돼요.".into(),
        };
    }
    match lang {
        Lang::En => explain_en(c),
        Lang::Ko => explain_ko(c),
    }
}

/// Exact clock times when minute and hour (and seconds) are plain values.
fn clock_times(c: &Cron) -> Option<Vec<String>> {
    let ms = c.minute.single_values()?;
    let hs = c.hour.single_values()?;
    let ss = match &c.seconds {
        Some(f) => f.single_values()?,
        None => vec![0],
    };
    if ms.len() * hs.len() * ss.len() > 6 {
        return None;
    }
    let mut v = Vec::new();
    for h in &hs {
        for m in &ms {
            for s in &ss {
                v.push(if c.seconds.is_some() && *s != 0 {
                    format!("{:02}:{:02}:{:02}", h, m, s)
                } else {
                    format!("{:02}:{:02}", h, m)
                });
            }
        }
    }
    Some(v)
}

fn date_parts(c: &Cron, lang: Lang) -> Vec<String> {
    let f = |x: &Field| if lang == Lang::En { field_en(x) } else { field_ko(x) };
    let mut parts = Vec::new();
    let dom = !(c.dom.raw == "*" || c.dom.raw == "?");
    let dow = !(c.dow.raw == "*" || c.dow.raw == "?");
    // "February 29" instead of "day 29 of the month, in February"
    if let (Some(days), Some(months), false) = (c.dom.single_values(), c.month.single_values(), dow) {
        if months.len() == 1 {
            let ds: Vec<String> = days.iter().map(|d| d.to_string()).collect();
            return vec![match lang {
                Lang::En => format!("on {} {}", MON_EN[months[0] as usize - 1], join_en(&ds)),
                Lang::Ko => format!("{}월 {}일", months[0], ds.join("·")),
            }];
        }
    }
    match (dom, dow, c.day_or_mode()) {
        (true, true, true) => parts.push(match lang {
            Lang::En => format!("{} or {} (cron runs when either matches)", f(&c.dom), f(&c.dow)),
            Lang::Ko => format!("{} 또는 {}(둘 중 하나만 맞아도 실행)", f(&c.dom), f(&c.dow)),
        }),
        _ => {
            if dom {
                parts.push(f(&c.dom));
            }
            if dow {
                parts.push(f(&c.dow));
            }
        }
    }
    if !c.month.is_full() {
        parts.push(f(&c.month));
    }
    parts
}

fn explain_en(c: &Cron) -> String {
    let mut parts = Vec::new();
    if let Some(times) = clock_times(c) {
        parts.push(format!("at {}", join_en(&times)));
    } else {
        if let Some(s) = &c.seconds {
            if s.raw != "0" {
                parts.push(field_en(s));
            }
        }
        let m = field_en(&c.minute);
        if c.seconds.is_some() && c.minute.is_full() && c.hour.is_full() {
            // "every 10 seconds" says it all
        } else if c.hour.is_full() {
            if m.starts_with("at minute") {
                parts.push(format!("{} past every hour", m));
            } else {
                parts.push(m);
            }
        } else {
            parts.push(m);
            parts.push(field_en(&c.hour));
        }
    }
    parts.extend(date_parts(c, Lang::En));
    let s = parts.join(", ");
    let mut ch = s.chars();
    match ch.next() {
        Some(f) => format!("{}{}.", f.to_uppercase(), ch.as_str()),
        None => String::new(),
    }
}

fn explain_ko(c: &Cron) -> String {
    let mut parts = date_parts(c, Lang::Ko);
    // Korean puts the date first: month before day.
    if !c.month.is_full() {
        let m = parts.pop().unwrap();
        parts.insert(0, m);
    }
    let clock = clock_times(c);
    if parts.is_empty() && clock.is_some() {
        parts.push("매일".into());
    }
    let time = if let Some(times) = clock {
        format!("{}에", times.join(", "))
    } else {
        let mut t = Vec::new();
        if !c.hour.is_full() {
            t.push(field_ko(&c.hour));
        } else if c.minute.single_values().is_some() {
            t.push("매시".to_string());
        }
        if !(c.seconds.is_some() && c.minute.is_full() && c.hour.is_full()) {
            t.push(field_ko(&c.minute));
        }
        if let Some(s) = &c.seconds {
            if s.raw != "0" {
                t.push(field_ko(s));
            }
        }
        t.join(" ")
    };
    let mut date = parts.join(", ");
    if !c.month.is_full() {
        date = date.replace("매월 ", "");
    }
    if date.is_empty() {
        format!("{} 실행돼요.", time)
    } else {
        format!("{} {} 실행돼요.", date, time)
    }
}
