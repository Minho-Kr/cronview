//! Conversion to systemd timer `OnCalendar=` expressions.

use crate::cron::{Cron, Field, Item};

pub struct Converted {
    pub on_calendar: Vec<String>,
    pub notes: Vec<String>,
}

/// Compact systemd form of a numeric field from its value set.
fn compress(vals: &[u32], lo: u32, hi: u32) -> String {
    if vals.is_empty() {
        return "*".into();
    }
    if vals.len() as u32 == hi - lo + 1 {
        return "*".into();
    }
    if vals.len() == 1 {
        return format!("{:02}", vals[0]);
    }
    // arithmetic progression that runs to the end of the range: a/step
    let step = vals[1] - vals[0];
    if vals.len() >= 3 && vals.windows(2).all(|w| w[1] - w[0] == step) && vals[vals.len() - 1] + step > hi {
        return format!("{:02}/{}", vals[0], step);
    }
    let mut parts = Vec::new();
    let mut i = 0;
    while i < vals.len() {
        let mut j = i;
        while j + 1 < vals.len() && vals[j + 1] == vals[j] + 1 {
            j += 1;
        }
        if j - i >= 2 {
            parts.push(format!("{:02}..{:02}", vals[i], vals[j]));
        } else {
            (i..=j).for_each(|k| parts.push(format!("{:02}", vals[k])));
        }
        i = j + 1;
    }
    parts.join(",")
}

const SD_DOW: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn dow_names(f: &Field) -> Option<String> {
    // Monday-first indexes, since systemd ranges cannot wrap around Sunday
    let idx: Vec<usize> = (0..7).filter(|i| f.contains(((*i + 1) % 7) as u32)).collect();
    if idx.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && idx[j + 1] == idx[j] + 1 {
            j += 1;
        }
        if j > i {
            parts.push(format!("{}..{}", SD_DOW[idx[i]], SD_DOW[idx[j]]));
        } else {
            parts.push(SD_DOW[idx[i]].to_string());
        }
        i = j + 1;
    }
    Some(parts.join(","))
}

fn sd_day(n: u32) -> String {
    SD_DOW[((n + 6) % 7) as usize].to_string()
}

pub fn to_systemd(c: &Cron, tz: Option<&str>) -> Converted {
    let mut notes = Vec::new();
    if c.reboot {
        return Converted {
            on_calendar: vec![],
            notes: vec!["@reboot has no OnCalendar= equivalent: use OnBootSec=1min in the [Timer] section".into()],
        };
    }
    let secs = c.seconds.as_ref().map(|f| compress(&f.values(), 0, 59)).unwrap_or_else(|| "00".into());
    let time = format!(
        "{}:{}:{}",
        compress(&c.hour.values(), 0, 23),
        compress(&c.minute.values(), 0, 59),
        secs
    );
    let month = compress(&c.month.values(), 1, 12);

    // day-of-month variants: plain values, and one per L item
    let mut dom_vars: Vec<String> = Vec::new();
    let plain = c.dom.values();
    if !plain.is_empty() {
        dom_vars.push(format!("-{}", compress(&plain, 1, 31)));
    }
    for it in &c.dom.items {
        if let Item::LastDay(n) = it {
            dom_vars.push(format!("~{:02}", n + 1));
        }
    }
    // day-of-week variants: (weekday spec, optional day override)
    let mut dow_vars: Vec<(String, Option<String>)> = Vec::new();
    if let Some(n) = dow_names(&c.dow) {
        dow_vars.push((n, None));
    }
    for it in &c.dow.items {
        match *it {
            Item::NthWeekday(d, k) => dow_vars.push((sd_day(d), Some(format!("-{:02}..{:02}", (k - 1) * 7 + 1, k * 7)))),
            Item::LastWeekday(d) => dow_vars.push((sd_day(d), Some("~01..07".into()))),
            _ => {}
        }
    }
    let tz_suffix = tz.map(|t| format!(" {}", t)).unwrap_or_default();
    let mk = |dow: Option<&str>, day: &str| {
        format!("{}*-{}{} {}{}", dow.map(|d| format!("{} ", d)).unwrap_or_default(), month, day, time, tz_suffix)
    };
    let mut out = Vec::new();
    let dom_restricted = !c.dom.is_full();
    let dow_restricted = !c.dow.is_full();
    if c.day_or_mode() {
        for d in &dom_vars {
            out.push(mk(None, d));
        }
        for (w, day) in &dow_vars {
            out.push(mk(Some(w), day.as_deref().unwrap_or("-*")));
        }
        notes.push("cron runs when day-of-month OR day-of-week matches; systemd ANDs them, so this needs one OnCalendar= line per side (a timer may list several)".into());
    } else if dow_restricted {
        for (w, day) in &dow_vars {
            match (day, dom_restricted) {
                (Some(_), true) => notes.push("a #n/L weekday combined with a day-of-month step cannot be expressed; line skipped".into()),
                (Some(day), false) => out.push(mk(Some(w), day)),
                (None, _) => {
                    for d in &dom_vars {
                        out.push(mk(Some(w), d));
                    }
                }
            }
        }
    } else {
        for d in &dom_vars {
            out.push(mk(None, d));
        }
    }
    Converted { on_calendar: out, notes }
}
