[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# cronview — Understand any cron expression and see when it really runs

cronview is an offline, single-binary cron toolbox. It explains an expression in plain English or Korean, lists the real upcoming runs in any time zone (including what daylight-saving time does to them), lints whole crontab files for the traps that bite in production, draws week/month calendars and HTML timelines, and converts schedules to systemd timers. The parser and scheduler are written from scratch; nothing is sent over the network.

## Killer features

- **`cronview lint`** — checks a crontab file (per-user or system format with a user field, `NAME=value` env lines, `CRON_TZ=`/`TZ=`) and flags:
  - the day-of-month + day-of-week **OR trap** (`0 0 15 * FRI` runs on the 15th *and* every Friday),
  - **impossible dates** (`0 0 30 2 *` never runs) and months that silently skip a day (`31` in April),
  - **stampedes**: several jobs starting in the same minute during the next week,
  - **DST gaps and repeats** in the job's time zone (a 02:30 job is skipped on spring-forward day; 01:30 happens twice in autumn),
  - unescaped `%` in commands, syntax errors, `@reboot`, a user field in the wrong kind of file.
  Exit status is 1 on errors (or on warnings with `--deny-warnings`), so it fits into CI.
- **`cronview calendar`** — a 24 × 7 week grid or a month calendar of runs right in the terminal, and `--html` for a self-contained timeline page that compares several expressions side by side.
- **`cronview convert`** — turns a cron expression into systemd `OnCalendar=` lines, including `L`, `5L`, `5#3`, wrapping weekday ranges and the OR rule (emitted as two lines).

## Features

- 5-field cron, 6-field with seconds first, macros (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`, `@reboot`).
- Month and weekday names (`JAN`, `mon-fri`), ranges, steps (`*/15`, `5/20`, `1-10/3`), lists, `7` = Sunday, wrapping weekday ranges (`FRI-MON`).
- `L` (last day of the month), `L-2`, `5L` (last Friday), `5#3` (third Friday). `W` is rejected with a clear message.
- Vixie-cron day semantics: if both day fields are restricted, a day matches when either one does.
- `explain` in English (`--lang en`) or Korean (`--lang ko`), with a per-field breakdown, warnings and the next three runs.
- `next` with `--tz` (IANA names via chrono-tz), `--from`, DST notes on every affected run and a list of runs skipped by a DST gap.
- Time-zone behaviour: a local time inside a DST gap does not run; a repeated local time runs once, except for jobs whose hour field is `*`, which run in both copies of the hour (the behaviour of classic cron for wildcard jobs).

## Install

```sh
cargo build --release
# binary: target/release/cronview  (cronview.exe on Windows)
```

## Usage

```text
$ cronview explain "*/15 9-18 * * 1-5" --tz Asia/Seoul
Every 15 minutes, between 09:00 and 18:59, on Monday through Friday.

  minute        */15         0,15,30,45
  hour          9-18         9,10,11,12,13,14,15,16,17,18
  day-of-month  *            any
  month         *            any
  day-of-week   1-5          1,2,3,4,5
  Next runs (Asia/Seoul): 2026-12-18 10:15:00, 2026-12-18 10:30:00, 2026-12-18 10:45:00

$ cronview explain "0 0 15 * FRI" --lang ko
매월 15일 또는 금요일(둘 중 하나만 맞아도 실행) 00:00에 실행돼요.

$ cronview next "30 2 * * *" --tz America/New_York --from 2027-03-13 -n 3
Sat 2027-03-13 02:30:00 -05:00  in 85d 6h
Mon 2027-03-15 02:30:00 -04:00  in 87d 5h
Tue 2027-03-16 02:30:00 -04:00  in 88d 5h
skipped: Sun 2027-03-14 02:30 does not exist in America/New_York (DST gap), so cron does not run then

$ cronview lint examples/crontab
examples/crontab:6: warning [dom-dow-or] both day-of-month '15' and day-of-week 'FRI' are set: cron runs when EITHER matches, not both
examples/crontab:7: error [never-runs] this schedule never fires (impossible date)
examples/crontab:8: warning [missing-day] day 31 does not exist in Feb, Apr, Jun, Sep, Nov: those months are skipped
examples/crontab:9: warning [dst-gap] 2027-03-14 02:30 does not exist in America/New_York (clocks jump forward): that run is skipped
examples/crontab:11: warning [percent] unescaped % in the command: cron turns it into a newline (write \% e.g. in date +\%F)
examples/crontab:12: warning [crowded-minute] 3 jobs (lines 12, 13, 14) start in the same minute 5 time(s) in the next 7 days, ...
...
13 job(s), 2 error(s), 8 warning(s)

$ cronview lint /etc/crontab --system --tz Europe/Berlin --deny-warnings

$ cronview calendar "0 */6 * * *" --tz UTC
0 */6 * * *  —  At minute 0, every 6 hours.
        Mon 01-04 Tue 01-05 Wed 01-06 Thu 01-07 Fri 01-08 Sat 01-09 Sun 01-10
  00:00         1         1         1         1         1         1         1
  01:00         ·         ·         ·         ·         ·         ·         ·
  ...

$ cronview calendar "0 22 * * 5L" --month --start 2027-01-01
$ cronview calendar "*/30 9-17 * * 1-5" "0 */4 * * *" --html timeline.html --days 14

$ cronview convert "0 0 15 * FRI" --tz Asia/Seoul
# 0 0 15 * FRI  —  At 00:00, on day 15 of the month or on Friday (cron runs when either matches).
[Timer]
OnCalendar=*-*-15 00:00:00 Asia/Seoul
OnCalendar=Fri *-*-* 00:00:00 Asia/Seoul
Persistent=false
```

Without `--tz`, the system time zone is used. `--from` accepts `YYYY-MM-DD` or `YYYY-MM-DD HH:MM[:SS]` in that zone.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution you submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
