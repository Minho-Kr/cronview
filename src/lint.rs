//! Crontab linter: syntax, the day-of-month/day-of-week OR trap, impossible
//! dates, stampedes (many jobs in the same minute), DST gaps/repeats, `%`.

use crate::cron::{days_in_month, Cron, Item};
use crate::schedule::{classify, local_times, next_n, transition_dates, LocalKind};
use chrono::{DateTime, Duration, Timelike, Utc};
use chrono_tz::Tz;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub line: usize,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub line: usize,
    pub cron: Cron,
    pub user: Option<String>,
    pub command: String,
    pub tz: Tz,
}

pub struct LintOptions {
    /// System crontab (/etc/crontab, /etc/cron.d): a user field follows the schedule.
    pub system: bool,
    pub tz: Tz,
    /// Report minutes where at least this many jobs start together.
    pub crowd_threshold: usize,
    pub from: DateTime<Utc>,
}

/// Splits off the first `n` whitespace-separated tokens, returning the rest verbatim.
fn split_fields(line: &str, n: usize) -> Option<(Vec<&str>, &str)> {
    let mut toks = Vec::new();
    let mut rest = line.trim_start();
    for _ in 0..n {
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        toks.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    Some((toks, rest))
}

fn is_env_line(line: &str) -> Option<(String, String)> {
    let first = line.chars().next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    let (k, v) = line.split_once('=')?;
    let k = k.trim();
    if !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
    Some((k.to_string(), v.to_string()))
}

fn has_unescaped_percent(cmd: &str) -> bool {
    let b = cmd.as_bytes();
    (0..b.len()).any(|i| b[i] == b'%' && (i == 0 || b[i - 1] != b'\\'))
}

pub fn parse_crontab(text: &str, opts: &LintOptions, findings: &mut Vec<Finding>) -> Vec<Job> {
    let mut jobs = Vec::new();
    let mut tz = opts.tz;
    let mut push = |line, severity, code, message: String| findings.push(Finding { line, severity, code, message });
    for (idx, raw) in text.lines().enumerate() {
        let ln = idx + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = is_env_line(line) {
            if k == "CRON_TZ" || k == "TZ" {
                match v.parse::<Tz>() {
                    Ok(t) => tz = t,
                    Err(_) => push(ln, Severity::Error, "bad-tz", format!("unknown time zone '{}' in {}", v, k)),
                }
            }
            continue;
        }
        if line.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            push(ln, Severity::Error, "syntax", "not a cron entry or NAME=value line".into());
            continue;
        }
        let nsched = if line.starts_with('@') { 1 } else { 5 };
        let need = nsched + usize::from(opts.system);
        let Some((toks, cmd)) = split_fields(line, need) else {
            push(ln, Severity::Error, "syntax", format!("expected {} schedule fields{} and a command", nsched, if opts.system { ", a user" } else { "" }));
            continue;
        };
        let expr = toks[..nsched].join(" ");
        let cron = match Cron::parse(&expr) {
            Ok(c) => c,
            Err(e) => {
                push(ln, Severity::Error, "syntax", e.0);
                continue;
            }
        };
        let user = if opts.system { Some(toks[nsched].to_string()) } else { None };
        if let Some(u) = &user {
            if u.starts_with('/') || u.contains('=') {
                push(ln, Severity::Warning, "user-field", format!("user field '{}' looks like a command: is this a per-user crontab? (drop --system)", u));
                continue;
            }
        }
        if let (None, Some(first)) = (&user, cmd.split_whitespace().next()) {
            if first == "root" && cmd.split_whitespace().count() > 1 {
                push(ln, Severity::Warning, "user-field", "command starts with 'root': this looks like a system crontab, try --system".into());
            }
        }
        if cmd.is_empty() {
            push(ln, Severity::Error, "no-command", "the entry has no command".into());
            continue;
        }
        if has_unescaped_percent(cmd) {
            push(ln, Severity::Warning, "percent", "unescaped % in the command: cron turns it into a newline (write \\% e.g. in date +\\%F)".into());
        }
        jobs.push(Job { line: ln, cron, user, command: cmd.to_string(), tz });
    }
    jobs
}

/// Checks that depend only on one expression.
pub fn check_expr(c: &Cron, tz: &Tz, from: DateTime<Utc>, line: usize) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut push = |severity, code, message: String| out.push(Finding { line, severity, code, message });
    if c.reboot {
        push(Severity::Info, "reboot", "@reboot runs once when the cron daemon starts, not on a schedule".into());
        return out;
    }
    if c.day_or_mode() {
        push(
            Severity::Warning,
            "dom-dow-or",
            format!(
                "both day-of-month '{}' and day-of-week '{}' are set: cron runs when EITHER matches, not both",
                c.dom.raw, c.dow.raw
            ),
        );
    }
    let next = next_n(c, tz, from, 1);
    if next.is_empty() {
        push(Severity::Error, "never-runs", "this schedule never fires (impossible date)".into());
        return out;
    }
    // Some (month, day) pairs may not exist, e.g. day 31 in April.
    if !c.dom.is_star() && !c.day_or_mode() {
        let months = c.month.values();
        for d in c.dom.values() {
            let missing: Vec<&str> = months
                .iter()
                .filter(|m| d > days_in_month(2024, **m))
                .map(|m| ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][*m as usize - 1])
                .collect();
            if !missing.is_empty() && missing.len() < months.len() {
                push(Severity::Warning, "missing-day", format!("day {} does not exist in {}: those months are skipped", d, missing.join(", ")));
            }
        }
        let only_feb29 = c.dom.values() == [29] && c.month.values() == [2] && !c.dom.has_special();
        if only_feb29 {
            let when = next[0].at.format("%Y-%m-%d");
            push(Severity::Info, "leap-day", format!("runs only on Feb 29 (leap years); next run {}", when));
        }
    }
    if c.dom.items.iter().any(|i| matches!(i, Item::NthWeekday(_, 5))) || c.dow.items.iter().any(|i| matches!(i, Item::NthWeekday(_, 5))) {
        push(Severity::Info, "fifth-week", "#5 only matches in months that have a fifth such weekday".into());
    }
    out.extend(dst_findings(c, tz, from, line));
    out
}

fn dst_findings(c: &Cron, tz: &Tz, from: DateTime<Utc>, line: usize) -> Vec<Finding> {
    let mut out = Vec::new();
    let every_hour = c.hour.is_full();
    let mut gap_seen = false;
    let mut twice_seen = false;
    for d in transition_dates(tz, from, 366) {
        for t in local_times(c, d) {
            match classify(tz, t) {
                LocalKind::Gap if !gap_seen && !every_hour => {
                    gap_seen = true;
                    out.push(Finding {
                        line,
                        severity: Severity::Warning,
                        code: "dst-gap",
                        message: format!("{} does not exist in {} (clocks jump forward): that run is skipped", t.format("%Y-%m-%d %H:%M"), tz),
                    });
                }
                LocalKind::Twice if !twice_seen => {
                    twice_seen = true;
                    let msg = if every_hour {
                        "happens twice (clocks go back): this every-hour job runs in both hours"
                    } else {
                        "happens twice (clocks go back): the job runs only once, at the first one"
                    };
                    out.push(Finding {
                        line,
                        severity: Severity::Warning,
                        code: "dst-repeat",
                        message: format!("{} in {} {}", t.format("%Y-%m-%d %H:%M"), tz, msg),
                    });
                }
                _ => {}
            }
        }
    }
    out
}

/// Groups of jobs that start in the same minute during the coming week.
pub fn crowd_findings(jobs: &[Job], opts: &LintOptions) -> Vec<Finding> {
    let to = opts.from + Duration::days(7);
    let mut by_minute: BTreeMap<i64, BTreeSet<usize>> = BTreeMap::new();
    for (i, j) in jobs.iter().enumerate() {
        let fires = crate::schedule::between(&j.cron, &j.tz, opts.from, to);
        // Jobs that run more often than every 15 minutes collide with everything; skip them.
        if fires.len() > 7 * 24 * 4 {
            continue;
        }
        for f in fires {
            by_minute.entry(f.at.timestamp() / 60).or_default().insert(i);
        }
    }
    let mut groups: BTreeMap<BTreeSet<usize>, (usize, i64)> = BTreeMap::new();
    for (min, set) in by_minute {
        if set.len() >= opts.crowd_threshold {
            let e = groups.entry(set).or_insert((0, min));
            e.0 += 1;
        }
    }
    groups
        .into_iter()
        .map(|(set, (count, first))| {
            let lines: Vec<String> = set.iter().map(|i| jobs[*i].line.to_string()).collect();
            let tz = jobs[*set.iter().next().unwrap()].tz;
            let t = DateTime::<Utc>::from_timestamp(first * 60, 0).unwrap().with_timezone(&tz);
            Finding {
                line: jobs[*set.iter().next().unwrap()].line,
                severity: Severity::Warning,
                code: "crowded-minute",
                message: format!(
                    "{} jobs (lines {}) start in the same minute {} time(s) in the next 7 days, first at {} {:02}:{:02} {}; consider staggering them",
                    set.len(),
                    lines.join(", "),
                    count,
                    t.format("%a %Y-%m-%d"),
                    t.hour(),
                    t.minute(),
                    tz
                ),
            }
        })
        .collect()
}

pub fn lint(text: &str, opts: &LintOptions) -> (Vec<Job>, Vec<Finding>) {
    let mut findings = Vec::new();
    let jobs = parse_crontab(text, opts, &mut findings);
    for j in &jobs {
        findings.extend(check_expr(&j.cron, &j.tz, opts.from, j.line));
    }
    findings.extend(crowd_findings(&jobs, opts));
    findings.sort_by_key(|f| (f.line, f.severity));
    (jobs, findings)
}
