use chrono::{DateTime, TimeZone, Utc};
use chrono_tz::Tz;
use cronview::cron::{Cron, Item};
use cronview::explain::{explain, Lang};
use cronview::lint::{lint, LintOptions, Severity};
use cronview::schedule::{next_n, DstNote};

fn utc(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

fn times(expr: &str, tz: Tz, from: &str, n: usize) -> Vec<String> {
    let c = Cron::parse(expr).unwrap();
    next_n(&c, &tz, utc(from), n).iter().map(|f| f.at.format("%Y-%m-%d %H:%M:%S %:z").to_string()).collect()
}

#[test]
fn parses_names_ranges_steps_lists() {
    let c = Cron::parse("*/15 9-18 * JAN,mar-May mon-FRI").unwrap();
    assert_eq!(c.minute.values(), vec![0, 15, 30, 45]);
    assert_eq!(c.hour.values(), (9..=18).collect::<Vec<_>>());
    assert_eq!(c.month.values(), vec![1, 3, 4, 5]);
    assert_eq!(c.dow.values(), vec![1, 2, 3, 4, 5]);
    // 7 is Sunday too, wrapping day-of-week range
    assert_eq!(Cron::parse("0 0 * * 7").unwrap().dow.values(), vec![0]);
    assert_eq!(Cron::parse("0 0 * * FRI-MON").unwrap().dow.values(), vec![0, 1, 5, 6]);
    // step from a value runs to the end of the range
    assert_eq!(Cron::parse("5/20 * * * *").unwrap().minute.values(), vec![5, 25, 45]);
    assert_eq!(Cron::parse("0 0 1-10/3 * *").unwrap().dom.values(), vec![1, 4, 7, 10]);
}

#[test]
fn parses_seconds_macros_and_specials() {
    let c = Cron::parse("*/10 * * * * *").unwrap();
    assert_eq!(c.seconds.unwrap().values().len(), 6);
    assert_eq!(Cron::parse("@daily").unwrap().hour.values(), vec![0]);
    assert!(Cron::parse("@reboot").unwrap().reboot);
    assert_eq!(Cron::parse("0 0 L * *").unwrap().dom.items, vec![Item::LastDay(0)]);
    assert_eq!(Cron::parse("0 0 * * 5#3").unwrap().dow.items, vec![Item::NthWeekday(5, 3)]);
    assert_eq!(Cron::parse("0 0 * * FRIL").unwrap().dow.items, vec![Item::LastWeekday(5)]);
}

#[test]
fn rejects_bad_expressions() {
    for bad in ["61 * * * *", "* * * *", "0 0 31-1 * *", "*/0 * * * *", "0 0 15W * *", "0 0 * * 5#6", "@sometimes", "0 0 ? * * *", "0 0 1 1 * 2027 x"] {
        assert!(Cron::parse(bad).is_err(), "{} should fail", bad);
    }
}

#[test]
fn explains_in_english() {
    let e = |s| explain(&Cron::parse(s).unwrap(), Lang::En);
    assert_eq!(e("*/15 9-18 * * 1-5"), "Every 15 minutes, between 09:00 and 18:59, on Monday through Friday.");
    assert_eq!(e("0 9,17 * * MON-FRI"), "At 09:00 and 17:00, on Monday through Friday.");
    assert_eq!(e("5 * * * *"), "At minute 5 past every hour.");
    assert_eq!(e("0 0 29 2 *"), "At 00:00, on February 29.");
    assert_eq!(e("0 22 * * 5L"), "At 22:00, on the last Friday of the month.");
    assert!(e("0 0 15 * FRI").contains("either matches"));
}

#[test]
fn explains_in_korean() {
    let k = |s| explain(&Cron::parse(s).unwrap(), Lang::Ko);
    assert_eq!(k("*/15 9-18 * * 1-5"), "월요일부터 금요일까지 9~18시 사이 15분마다 실행돼요.");
    assert_eq!(k("0 0 1 * *"), "매월 1일 00:00에 실행돼요.");
    assert_eq!(k("30 2 * * *"), "매일 02:30에 실행돼요.");
    assert_eq!(k("0 10 * * 5#3"), "매월 셋째 금요일 10:00에 실행돼요.");
}

#[test]
fn next_runs_in_time_zone() {
    let seoul: Tz = "Asia/Seoul".parse().unwrap();
    assert_eq!(
        times("0 9 * * 1-5", seoul, "2026-12-18T00:30:00Z", 3),
        vec!["2026-12-21 09:00:00 +09:00", "2026-12-22 09:00:00 +09:00", "2026-12-23 09:00:00 +09:00"]
    );
}

#[test]
fn next_runs_feb_29_and_last_day() {
    assert_eq!(times("0 0 29 2 *", Tz::UTC, "2026-12-18T00:00:00Z", 2), vec!["2028-02-29 00:00:00 +00:00", "2032-02-29 00:00:00 +00:00"]);
    assert_eq!(times("0 12 L * *", Tz::UTC, "2028-01-31T13:00:00Z", 1), vec!["2028-02-29 12:00:00 +00:00"]);
    assert_eq!(times("0 10 * * 5#3", Tz::UTC, "2027-01-01T00:00:00Z", 1), vec!["2027-01-15 10:00:00 +00:00"]);
    assert!(times("0 0 30 2 *", Tz::UTC, "2026-01-01T00:00:00Z", 1).is_empty());
}

#[test]
fn dst_gap_is_skipped_and_repeat_runs_once() {
    let ny: Tz = "America/New_York".parse().unwrap();
    // 2027-03-14 02:30 does not exist in New York
    assert_eq!(
        times("30 2 * * *", ny, "2027-03-13T12:00:00Z", 2),
        vec!["2027-03-15 02:30:00 -04:00", "2027-03-16 02:30:00 -04:00"]
    );
    // 2027-11-07 01:30 happens twice; a fixed-hour job runs once
    let r = times("30 1 * * *", ny, "2027-11-07T00:00:00Z", 2);
    assert_eq!(r, vec!["2027-11-07 01:30:00 -04:00", "2027-11-08 01:30:00 -05:00"]);
    // an every-hour job runs in both copies of the repeated hour
    let c = Cron::parse("0 * * * *").unwrap();
    let f = next_n(&c, &ny, utc("2027-11-07T04:30:00Z"), 2);
    assert_eq!(f[0].note, Some(DstNote::AmbiguousFirst));
    assert_eq!(f[1].note, Some(DstNote::Repeated));
    assert_eq!((f[1].at - f[0].at).num_minutes(), 60);
}

#[test]
fn dom_dow_or_semantics() {
    // day 13 OR Friday
    let r = times("0 0 13 * 5", Tz::UTC, "2027-08-01T00:00:00Z", 3);
    assert_eq!(r, vec!["2027-08-06 00:00:00 +00:00", "2027-08-13 00:00:00 +00:00", "2027-08-20 00:00:00 +00:00"]);
    // a '*'-prefixed day-of-month keeps AND semantics (Vixie cron)
    let r = times("0 0 */2 * 1", Tz::UTC, "2027-08-01T00:00:00Z", 2);
    assert_eq!(r, vec!["2027-08-09 00:00:00 +00:00", "2027-08-23 00:00:00 +00:00"]);
}

fn opts(system: bool) -> LintOptions {
    LintOptions { system, tz: Tz::UTC, crowd_threshold: 3, from: Utc.with_ymd_and_hms(2026, 12, 18, 0, 0, 0).unwrap() }
}

#[test]
fn lint_finds_traps() {
    let tab = "CRON_TZ=America/New_York\n0 0 15 * FRI a\n0 0 30 2 * b\n30 2 * * * c\n0 3 * * * date +%F\n0 4 * * * x\n0 4 * * * y\n0 4 * * 1-5 z\n0 0 31 * * m\n";
    let (jobs, f) = lint(tab, &opts(false));
    assert_eq!(jobs.len(), 8);
    let has = |line: usize, code: &str| f.iter().any(|x| x.line == line && x.code == code);
    assert!(has(2, "dom-dow-or"));
    assert!(has(3, "never-runs"));
    assert!(has(4, "dst-gap"));
    assert!(has(5, "percent"));
    assert!(has(6, "crowded-minute"));
    assert!(has(9, "missing-day"));
    assert_eq!(f.iter().filter(|x| x.severity == Severity::Error).count(), 1);
}

#[test]
fn lint_system_crontab_and_syntax_errors() {
    let tab = "SHELL=/bin/sh\n# comment\n*/5 * * * * root /usr/bin/check\n@daily www-data /x\n0 0 * * * /bin/oops\n61 * * * * root y\nnot a line\n";
    let (jobs, f) = lint(tab, &opts(true));
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].user.as_deref(), Some("root"));
    assert_eq!(jobs[0].command, "/usr/bin/check");
    assert!(f.iter().any(|x| x.line == 5 && x.code == "user-field"));
    assert!(f.iter().any(|x| x.line == 6 && x.code == "syntax"));
    assert!(f.iter().any(|x| x.line == 7 && x.code == "syntax"));
}

#[test]
fn converts_to_systemd() {
    let conv = |s: &str| cronview::convert::to_systemd(&Cron::parse(s).unwrap(), None).on_calendar;
    assert_eq!(conv("*/15 9-18 * * 1-5"), vec!["Mon..Fri *-*-* 09..18:00/15:00"]);
    assert_eq!(conv("0 22 * * 5L"), vec!["Fri *-*~01..07 22:00:00"]);
    assert_eq!(conv("0 10 * * 5#3"), vec!["Fri *-*-15..21 10:00:00"]);
    assert_eq!(conv("0 0 15 * FRI"), vec!["*-*-15 00:00:00", "Fri *-*-* 00:00:00"]);
    assert_eq!(conv("0 0 * * 5-1"), vec!["Mon,Fri..Sun *-*-* 00:00:00"]);
    assert!(conv("@reboot").is_empty());
}
