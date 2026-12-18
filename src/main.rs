use anyhow::{bail, Context, Result};
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use clap::{Parser, Subcommand, ValueEnum};
use cronview::explain::{explain, Lang};
use cronview::lint::{check_expr, lint, LintOptions, Severity};
use cronview::schedule::{next_n, DstNote};
use cronview::{calendar, convert, Cron};
use std::io::{IsTerminal, Read};

#[derive(Parser)]
#[command(name = "cronview", version, about = "Understand any cron expression and see when it really runs")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum LangArg {
    En,
    Ko,
}

#[derive(Subcommand)]
enum Cmd {
    /// Explain an expression in plain language
    Explain {
        expr: String,
        #[arg(long, value_enum, default_value = "en")]
        lang: LangArg,
        /// Time zone for the preview of upcoming runs (default: system zone)
        #[arg(long)]
        tz: Option<String>,
    },
    /// List the next runs
    Next {
        expr: String,
        #[arg(short = 'n', long, default_value_t = 10)]
        count: usize,
        #[arg(long)]
        tz: Option<String>,
        /// Start after this local time, e.g. "2027-03-14 00:00" (default: now)
        #[arg(long)]
        from: Option<String>,
    },
    /// Lint a crontab file ("-" for stdin)
    Lint {
        file: String,
        /// System crontab format (/etc/crontab, /etc/cron.d): a user field follows the schedule
        #[arg(long)]
        system: bool,
        /// Default time zone of the jobs (CRON_TZ=/TZ= lines override it)
        #[arg(long)]
        tz: Option<String>,
        /// Flag minutes where at least this many jobs start together
        #[arg(long, default_value_t = 3)]
        crowd: usize,
        #[arg(long)]
        from: Option<String>,
        /// Exit with status 1 on warnings too
        #[arg(long)]
        deny_warnings: bool,
    },
    /// Show runs on a week or month grid, or write an HTML timeline
    Calendar {
        #[arg(required = true)]
        exprs: Vec<String>,
        /// Month view instead of the week view
        #[arg(long)]
        month: bool,
        /// First day (YYYY-MM-DD); default: this week's Monday or this month
        #[arg(long)]
        start: Option<String>,
        #[arg(long)]
        tz: Option<String>,
        /// Write an HTML timeline to this file
        #[arg(long)]
        html: Option<String>,
        /// Days covered by the HTML timeline
        #[arg(long, default_value_t = 14)]
        days: i64,
        #[arg(long)]
        no_color: bool,
    },
    /// Convert to a systemd timer OnCalendar= expression
    Convert {
        expr: String,
        /// Append this time zone to the OnCalendar= value
        #[arg(long)]
        tz: Option<String>,
    },
}

fn system_tz() -> Tz {
    iana_time_zone::get_timezone().ok().and_then(|s| s.parse().ok()).unwrap_or(Tz::UTC)
}

fn get_tz(tz: &Option<String>) -> Result<Tz> {
    match tz {
        Some(s) => s.parse::<Tz>().map_err(|_| anyhow::anyhow!("unknown time zone '{}' (use an IANA name like Asia/Seoul)", s)),
        None => Ok(system_tz()),
    }
}

fn parse_from(from: &Option<String>, tz: &Tz) -> Result<DateTime<Utc>> {
    let Some(s) = from else { return Ok(Utc::now()) };
    let s = s.trim().replace('T', " ");
    let naive = NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M"))
        .or_else(|_| NaiveDate::parse_from_str(&s, "%Y-%m-%d").map(|d| d.and_hms_opt(0, 0, 0).unwrap()))
        .with_context(|| format!("cannot read --from '{}' (use YYYY-MM-DD HH:MM)", s))?;
    let local = tz.from_local_datetime(&naive).earliest().context("--from falls in a DST gap")?;
    // "from" is inclusive for the user: look for runs after one second earlier
    Ok(local.with_timezone(&Utc) - chrono::Duration::seconds(1))
}

fn parse_expr(e: &str) -> Result<Cron> {
    Cron::parse(e).map_err(|err| anyhow::anyhow!("invalid cron expression '{}': {}", e, err))
}

fn human_delta(secs: i64) -> String {
    let (d, h, m) = (secs / 86400, secs % 86400 / 3600, secs % 3600 / 60);
    match (d, h) {
        (0, 0) => format!("in {}m", m),
        (0, _) => format!("in {}h {}m", h, m),
        _ => format!("in {}d {}h", d, h),
    }
}

fn sev_label(s: Severity, color: bool) -> String {
    let (t, c) = match s {
        Severity::Error => ("error", "31"),
        Severity::Warning => ("warning", "33"),
        Severity::Info => ("info", "36"),
    };
    if color {
        format!("\x1b[{}m{}\x1b[0m", c, t)
    } else {
        t.to_string()
    }
}

fn main() {
    // Exit quietly when piped into `head` instead of panicking on a closed pipe.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    if let Err(e) = run() {
        eprintln!("cronview: {:#}", e);
        std::process::exit(2);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    match cli.cmd {
        Cmd::Explain { expr, lang, tz } => {
            let c = parse_expr(&expr)?;
            let tz = get_tz(&tz)?;
            let lang = match lang {
                LangArg::En => Lang::En,
                LangArg::Ko => Lang::Ko,
            };
            println!("{}", explain(&c, lang));
            if !c.reboot {
                println!();
                let mut fields = vec![];
                if let Some(s) = &c.seconds {
                    fields.push(("second", s));
                }
                fields.extend([("minute", &c.minute), ("hour", &c.hour), ("day-of-month", &c.dom), ("month", &c.month), ("day-of-week", &c.dow)]);
                for (n, f) in fields {
                    println!("  {:<13} {:<12} {}", n, f.raw, explain_values(f));
                }
                for f in check_expr(&c, &tz, Utc::now(), 0) {
                    println!("  {}: {}", sev_label(f.severity, color), f.message);
                }
                let next = next_n(&c, &tz, Utc::now(), 3);
                if !next.is_empty() {
                    let label = if lang == Lang::Ko { "다음 실행" } else { "Next runs" };
                    let list: Vec<String> = next.iter().map(|f| f.at.format("%Y-%m-%d %H:%M:%S").to_string()).collect();
                    println!("  {} ({}): {}", label, tz, list.join(", "));
                }
            }
        }
        Cmd::Next { expr, count, tz, from } => {
            let c = parse_expr(&expr)?;
            let tz = get_tz(&tz)?;
            if c.reboot {
                println!("@reboot runs once when the cron daemon starts; it has no calendar schedule.");
                return Ok(());
            }
            let from = parse_from(&from, &tz)?;
            let runs = next_n(&c, &tz, from, count);
            if runs.is_empty() {
                bail!("'{}' never runs (checked the next 28 years)", expr);
            }
            let now = Utc::now();
            let last = runs[runs.len() - 1].at.with_timezone(&Utc);
            let span = (last - from).num_days() + 2;
            let mut skipped = Vec::new();
            for d in cronview::schedule::transition_dates(&tz, from, span) {
                for t in cronview::schedule::local_times(&c, d) {
                    if cronview::schedule::classify(&tz, t) == cronview::schedule::LocalKind::Gap {
                        skipped.push(t);
                    }
                }
            }
            for f in runs {
                let note = match f.note {
                    Some(DstNote::AmbiguousFirst) => "  [DST: this local time happens twice; first one]",
                    Some(DstNote::Repeated) => "  [DST: repeated hour]",
                    None => "",
                };
                let delta = (f.at.with_timezone(&Utc) - now).num_seconds();
                let rel = if delta >= 0 { human_delta(delta) } else { String::new() };
                println!("{}  {:<12}{}", f.at.format("%a %Y-%m-%d %H:%M:%S %:z"), rel, note);
            }
            for t in skipped.iter().take(5) {
                println!("skipped: {} does not exist in {} (DST gap), so cron does not run then", t.format("%a %Y-%m-%d %H:%M"), tz);
            }
        }
        Cmd::Lint { file, system, tz, crowd, from, deny_warnings } => {
            let text = if file == "-" {
                let mut s = String::new();
                std::io::stdin().read_to_string(&mut s)?;
                s
            } else {
                std::fs::read_to_string(&file).with_context(|| format!("cannot read {}", file))?
            };
            let tz = get_tz(&tz)?;
            let opts = LintOptions { system, tz, crowd_threshold: crowd.max(2), from: parse_from(&from, &tz)? };
            let (jobs, findings) = lint(&text, &opts);
            for f in &findings {
                println!("{}:{}: {} [{}] {}", file, f.line, sev_label(f.severity, color), f.code, f.message);
            }
            let errors = findings.iter().filter(|f| f.severity == Severity::Error).count();
            let warnings = findings.iter().filter(|f| f.severity == Severity::Warning).count();
            println!("{} job(s), {} error(s), {} warning(s)", jobs.len(), errors, warnings);
            if errors > 0 || (deny_warnings && warnings > 0) {
                std::process::exit(1);
            }
        }
        Cmd::Calendar { exprs, month, start, tz, html, days, no_color } => {
            let tz = get_tz(&tz)?;
            let crons: Vec<(String, Cron)> = exprs.iter().map(|e| Ok((e.clone(), parse_expr(e)?))).collect::<Result<_>>()?;
            let today = Utc::now().with_timezone(&tz).date_naive();
            let start = match start {
                Some(s) => NaiveDate::parse_from_str(&s, "%Y-%m-%d").with_context(|| format!("bad --start '{}'", s))?,
                None if month || html.is_some() => today,
                None => today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64),
            };
            if let Some(path) = html {
                std::fs::write(&path, calendar::html_timeline(&crons, &tz, start, days.clamp(1, 366)))?;
                println!("wrote {} ({} day(s) from {})", path, days, start);
                return Ok(());
            }
            let color = color && !no_color;
            for (src, c) in &crons {
                println!("{}  —  {}", src, explain(c, Lang::En));
                if month {
                    println!("{}", calendar::month_grid(c, &tz, start.year(), start.month(), color));
                } else {
                    println!("{}", calendar::week_grid(c, &tz, start, color));
                }
            }
        }
        Cmd::Convert { expr, tz } => {
            let c = parse_expr(&expr)?;
            if let Some(t) = &tz {
                get_tz(&Some(t.clone()))?;
            }
            let conv = convert::to_systemd(&c, tz.as_deref());
            println!("# {}  —  {}", expr, explain(&c, Lang::En));
            println!("[Timer]");
            for l in &conv.on_calendar {
                println!("OnCalendar={}", l);
            }
            if c.reboot {
                println!("OnBootSec=1min");
            }
            println!("Persistent=false");
            for n in &conv.notes {
                println!("# note: {}", n);
            }
            if !conv.on_calendar.is_empty() {
                println!("# check with: systemd-analyze calendar --iterations=5 '{}'", conv.on_calendar[0]);
            }
        }
    }
    Ok(())
}

fn explain_values(f: &cronview::cron::Field) -> String {
    if f.is_full() {
        return "any".into();
    }
    let v = f.values();
    let mut s = v.iter().take(12).map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    if v.len() > 12 {
        s += &format!(",… ({} values)", v.len());
    }
    if f.has_special() {
        if !s.is_empty() {
            s += " + ";
        }
        s += "special (L/#)";
    }
    s
}
