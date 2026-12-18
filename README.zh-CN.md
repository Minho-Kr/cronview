[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# cronview — 看懂任何 cron 表达式，并查看它实际何时运行

cronview 是一个离线运行的单文件 cron 工具箱。它用通俗的英文或韩文解释表达式，列出任意时区中真实的后续运行时间（包括夏令时对它们的影响），检查整个 crontab 文件中会在生产环境出问题的陷阱，绘制周/月日历和 HTML 时间线，并能转换为 systemd 定时器。解析器和调度器均从零编写，不会向网络发送任何内容。

## 杀手级功能

- **`cronview lint`** — 检查 crontab 文件（用户格式，或带用户字段的系统格式，`NAME=value` 环境变量行，`CRON_TZ=`/`TZ=`），并指出：
  - 同时设置日期（day-of-month）和星期（day-of-week）时的 **OR 陷阱**（`0 0 15 * FRI` 会在 15 号 *以及* 每个星期五运行）
  - **不可能的日期**（`0 0 30 2 *` 永远不会运行），以及悄悄跳过某天的月份（4 月的 `31` 号）
  - **扎堆运行**：未来一周内多个任务在同一分钟启动
  - 任务所在时区的 **夏令时空档与重复**（春季拨快那天 02:30 的任务会被跳过；秋季 01:30 会出现两次）
  - 命令中未转义的 `%`、语法错误、`@reboot`、出现在错误文件格式中的用户字段
  出现错误时（使用 `--deny-warnings` 时警告也算）退出码为 1，方便接入 CI。
- **`cronview calendar`** — 直接在终端里用 24 × 7 的周网格或月历显示运行次数；`--html` 生成可并排比较多个表达式的独立时间线页面。
- **`cronview convert`** — 把 cron 表达式转换为 systemd 的 `OnCalendar=` 行，支持 `L`、`5L`、`5#3`、跨周日的星期范围以及 OR 规则（输出为两行）。

## 功能

- 5 字段 cron、秒在最前的 6 字段、宏（`@yearly`、`@annually`、`@monthly`、`@weekly`、`@daily`、`@midnight`、`@hourly`、`@reboot`）
- 月份和星期名称（`JAN`、`mon-fri`）、范围、步长（`*/15`、`5/20`、`1-10/3`）、列表、`7` = 星期日、跨越的星期范围（`FRI-MON`）
- `L`（当月最后一天）、`L-2`、`5L`（最后一个星期五）、`5#3`（第三个星期五）。`W` 会被拒绝并给出清晰提示。
- Vixie cron 的日期规则：两个日期字段都被限定时，任意一个匹配即运行。
- `explain` 支持英文（`--lang en`）或韩文（`--lang ko`），并显示逐字段分析、警告和接下来三次运行。
- `next` 支持 `--tz`（chrono-tz 的 IANA 名称）和 `--from`，为受夏令时影响的每次运行加注，并列出因夏令时空档而跳过的运行。
- 时区行为：落在夏令时空档内的本地时间不会运行；重复的本地时间只运行一次，但小时字段为 `*` 的任务会在重复的那个小时里再次运行（这是传统 cron 对通配任务的行为）。

## 安装

```sh
cargo build --release
# 可执行文件：target/release/cronview（Windows 上为 cronview.exe）
```

## 用法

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

不指定 `--tz` 时使用系统时区。`--from` 接受该时区下的 `YYYY-MM-DD` 或 `YYYY-MM-DD HH:MM[:SS]`。

## 许可证

可任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT) 使用。
