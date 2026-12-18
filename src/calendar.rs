//! Terminal week/month grids of firings and a self-contained HTML timeline.

use crate::cron::Cron;
use crate::schedule::{between, Firing};
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

fn day_start(tz: &Tz, d: NaiveDate) -> DateTime<Utc> {
    // earliest instant of the local day (midnight may not exist in some zones)
    let mut t = d.and_hms_opt(0, 0, 0).unwrap();
    for _ in 0..4 {
        if let Some(x) = tz.from_local_datetime(&t).earliest() {
            return x.with_timezone(&Utc);
        }
        t += Duration::hours(1);
    }
    Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).unwrap())
}

fn firings_on_days(c: &Cron, tz: &Tz, start: NaiveDate, days: i64) -> Vec<Firing> {
    between(c, tz, day_start(tz, start), day_start(tz, start + Duration::days(days)))
}

fn cell(n: usize, width: usize, color: bool) -> String {
    let s = if n == 0 { "·".to_string() } else if n > 999 { "999+".into() } else { n.to_string() };
    let pad = " ".repeat(width.saturating_sub(s.chars().count()));
    if color && n > 0 {
        let code = if n >= 30 { "1;32" } else if n >= 4 { "32" } else { "36" };
        format!("{}\x1b[{}m{}\x1b[0m", pad, code, s)
    } else if color {
        format!("{}\x1b[2m{}\x1b[0m", pad, s)
    } else {
        format!("{}{}", pad, s)
    }
}

/// 24 rows (hours) × 7 columns (days starting at `start`); each cell = runs in that hour.
pub fn week_grid(c: &Cron, tz: &Tz, start: NaiveDate, color: bool) -> String {
    let fires = firings_on_days(c, tz, start, 7);
    let mut counts = [[0usize; 7]; 24];
    for f in &fires {
        let d = (f.at.date_naive() - start).num_days();
        if (0..7).contains(&d) {
            counts[f.at.hour() as usize][d as usize] += 1;
        }
    }
    let mut s = String::from("       ");
    for i in 0..7 {
        let d = start + Duration::days(i);
        s += &format!(" {:>9}", d.format("%a %m-%d").to_string());
    }
    s.push('\n');
    for (h, row) in counts.iter().enumerate() {
        s += &format!("  {:02}:00", h);
        for n in row {
            s += &format!(" {}", cell(*n, 9, color));
        }
        s.push('\n');
    }
    s += &format!("  {} run(s) in this week ({})\n", fires.len(), tz);
    s
}

/// Classic month calendar; each day shows how many times the job runs.
pub fn month_grid(c: &Cron, tz: &Tz, year: i32, month: u32, color: bool) -> String {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let days = crate::cron::days_in_month(year, month) as i64;
    let fires = firings_on_days(c, tz, first, days);
    let mut per_day = vec![0usize; days as usize + 1];
    for f in &fires {
        let d = f.at.date_naive();
        if d.month() == month && d.year() == year {
            per_day[d.day() as usize] += 1;
        }
    }
    let mut s = format!("  {}\n ", first.format("%B %Y"));
    for n in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
        s += &format!(" {:<8}", n);
    }
    s.push_str("\n ");
    let offset = first.weekday().num_days_from_monday() as usize;
    s += &" ".repeat(9 * offset);
    for (d, &n) in per_day.iter().enumerate().skip(1) {
        let runs = if n == 0 { "".to_string() } else { format!("×{}", n.min(9999)) };
        let plain = format!("{:>2} {:<5}", d, runs);
        let txt = if color && n > 0 {
            format!("{:>2} \x1b[32m{:<5}\x1b[0m", d, runs)
        } else if color {
            format!("\x1b[2m{}\x1b[0m", plain)
        } else {
            plain
        };
        s += &format!(" {}", txt);
        if (offset + d).is_multiple_of(7) {
            s.push_str("\n ");
        }
    }
    s = s.trim_end().to_string();
    s += &format!("\n  {} run(s) in {} ({})\n", fires.len(), first.format("%B %Y"), tz);
    s
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const COLORS: [&str; 6] = ["#2563eb", "#dc2626", "#16a34a", "#d97706", "#7c3aed", "#0891b2"];

/// Self-contained HTML page: one row per day, a tick per firing, one color per expression.
pub fn html_timeline(exprs: &[(String, Cron)], tz: &Tz, start: NaiveDate, days: i64) -> String {
    let (left, width, row) = (110.0, 960.0, 26.0);
    let height = row * days as f64 + 40.0;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" font-family=\"sans-serif\" font-size=\"12\">",
        left + width + 20.0,
        height
    );
    for h in (0..=24).step_by(3) {
        let x = left + width * h as f64 / 24.0;
        svg += &format!("<line x1=\"{x}\" y1=\"18\" x2=\"{x}\" y2=\"{}\" stroke=\"#e5e7eb\"/><text x=\"{x}\" y=\"13\" text-anchor=\"middle\" fill=\"#6b7280\">{:02}:00</text>", height - 10.0, h);
    }
    for i in 0..days {
        let d = start + Duration::days(i);
        let y = 24.0 + row * i as f64;
        svg += &format!("<text x=\"8\" y=\"{}\" fill=\"#374151\">{}</text>", y + 15.0, d.format("%a %Y-%m-%d"));
        svg += &format!("<rect x=\"{left}\" y=\"{y}\" width=\"{width}\" height=\"{}\" fill=\"{}\"/>", row - 4.0, if i % 2 == 0 { "#f9fafb" } else { "#f3f4f6" });
    }
    let mut legend = String::new();
    for (k, (src, c)) in exprs.iter().enumerate() {
        let color = COLORS[k % COLORS.len()];
        let fires = firings_on_days(c, tz, start, days);
        let lane = (row - 6.0) / exprs.len() as f64;
        for f in &fires {
            let d = (f.at.date_naive() - start).num_days();
            if !(0..days).contains(&d) {
                continue;
            }
            let secs = f.at.num_seconds_from_midnight() as f64;
            let x = left + width * secs / 86400.0;
            let y = 25.0 + row * d as f64 + lane * k as f64;
            svg += &format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"2\" height=\"{:.1}\" fill=\"{}\"><title>{} — {}</title></rect>",
                x, y, lane.max(2.0), color, esc(src), f.at.format("%Y-%m-%d %H:%M:%S %Z")
            );
        }
        legend += &format!(
            "<li><span style=\"background:{}\"></span><code>{}</code> — {} — {} run(s)</li>",
            color,
            esc(src),
            esc(&crate::explain::explain(c, crate::explain::Lang::En)),
            fires.len()
        );
    }
    svg += "</svg>";
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>cronview timeline</title>\
<style>body{{font-family:sans-serif;margin:24px;color:#111827}}ul{{list-style:none;padding:0}}li{{margin:4px 0}}\
li span{{display:inline-block;width:12px;height:12px;margin-right:8px;border-radius:2px}}</style></head>\
<body><h1>cronview timeline</h1><p>{} day(s) from {} in {}. Hover a tick to see the exact time.</p><ul>{}</ul>{}</body></html>\n",
        days, start, tz, legend, svg
    )
}
