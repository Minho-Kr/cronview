[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# cronview — 어떤 cron 표현식이든 이해하고, 실제로 언제 실행되는지 확인하세요

cronview는 오프라인에서 동작하는 단일 실행 파일 cron 도구예요. 표현식을 쉬운 영어나 한국어로 설명하고, 원하는 시간대에서 실제 다음 실행 시각을 (서머타임이 어떤 영향을 주는지까지) 보여 줘요. crontab 파일 전체를 검사해 운영 중에 문제를 일으키는 함정을 찾아내고, 주간/월간 달력과 HTML 타임라인을 그리고, systemd 타이머로 변환해 줘요. 파서와 스케줄러는 처음부터 직접 작성했고, 네트워크로는 아무것도 보내지 않아요.

## 핵심 기능

- **`cronview lint`** — crontab 파일(사용자용 또는 사용자 필드가 있는 시스템 형식, `NAME=value` 환경 변수 줄, `CRON_TZ=`/`TZ=`)을 검사해서 다음을 알려 줘요.
  - 일(day-of-month)과 요일(day-of-week)을 함께 쓸 때의 **OR 함정** (`0 0 15 * FRI`는 15일 *그리고* 매주 금요일에 실행돼요)
  - **불가능한 날짜** (`0 0 30 2 *`는 절대 실행되지 않아요)와 조용히 건너뛰는 달 (4월의 `31`일)
  - **동시 실행 몰림**: 다음 일주일 동안 같은 분에 여러 작업이 시작되는 경우
  - 작업 시간대의 **서머타임 공백과 반복** (봄에 시계가 당겨지는 날에는 02:30 작업이 건너뛰어지고, 가을에는 01:30이 두 번 있어요)
  - 명령어 안의 이스케이프되지 않은 `%`, 문법 오류, `@reboot`, 맞지 않는 형식의 사용자 필드
  오류가 있으면(또는 `--deny-warnings`를 주면 경고가 있어도) 종료 코드 1을 반환하므로 CI에 넣기 좋아요.
- **`cronview calendar`** — 터미널에서 24 × 7 주간 격자나 월간 달력으로 실행 횟수를 보여 주고, `--html`로 여러 표현식을 나란히 비교하는 독립 실행형 타임라인 페이지를 만들어요.
- **`cronview convert`** — cron 표현식을 systemd `OnCalendar=` 줄로 바꿔 줘요. `L`, `5L`, `5#3`, 일요일을 넘어가는 요일 범위, OR 규칙(두 줄로 출력)까지 처리해요.

## 기능

- 5필드 cron, 초가 맨 앞에 오는 6필드, 매크로 (`@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`, `@reboot`)
- 월·요일 이름 (`JAN`, `mon-fri`), 범위, 간격 (`*/15`, `5/20`, `1-10/3`), 목록, `7` = 일요일, 넘어가는 요일 범위 (`FRI-MON`)
- `L` (그 달의 마지막 날), `L-2`, `5L` (마지막 금요일), `5#3` (셋째 금요일). `W`는 명확한 메시지와 함께 거부해요.
- Vixie cron의 날짜 규칙: 두 날짜 필드가 모두 지정되면 둘 중 하나만 맞아도 실행돼요.
- `explain`은 영어(`--lang en`)나 한국어(`--lang ko`)로 설명하고, 필드별 분석, 경고, 다음 세 번의 실행을 함께 보여 줘요.
- `next`는 `--tz`(chrono-tz의 IANA 이름), `--from`을 지원하고, 서머타임 영향을 받는 실행마다 표시하며 서머타임 공백 때문에 건너뛴 실행도 알려 줘요.
- 시간대 처리: 서머타임 공백 안의 현지 시각은 실행되지 않아요. 반복되는 현지 시각은 한 번만 실행되지만, 시(hour) 필드가 `*`인 작업은 반복되는 시간에도 실행돼요 (와일드카드 작업에 대한 전통적인 cron 동작이에요).

## 설치

```sh
cargo build --release
# 실행 파일: target/release/cronview  (Windows에서는 cronview.exe)
```

## 사용법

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

`--tz`를 주지 않으면 시스템 시간대를 써요. `--from`은 그 시간대 기준의 `YYYY-MM-DD` 또는 `YYYY-MM-DD HH:MM[:SS]` 형식을 받아요.

## 라이선스

[Apache License 2.0](LICENSE-APACHE)과 [MIT 라이선스](LICENSE-MIT) 중 원하는 쪽을 골라 쓸 수 있어요.
