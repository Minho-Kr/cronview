[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# cronview — どんな cron 式も理解し、実際にいつ動くのかを確かめる

cronview はオフラインで動く単一バイナリの cron ツールです。式をわかりやすい英語または韓国語で説明し、任意のタイムゾーンで実際の次回実行時刻を(夏時間がどう影響するかも含めて)表示します。crontab ファイル全体を検査して本番環境で問題になる落とし穴を見つけ、週・月のカレンダーや HTML タイムラインを描き、systemd タイマーに変換します。パーサーとスケジューラーはゼロから書いており、ネットワークには何も送信しません。

## キラー機能

- **`cronview lint`** — crontab ファイル(ユーザー用、またはユーザーフィールド付きのシステム形式、`NAME=value` の環境変数行、`CRON_TZ=`/`TZ=`)を検査し、次を指摘します。
  - 日(day-of-month)と曜日(day-of-week)を併用したときの **OR の罠**(`0 0 15 * FRI` は 15 日 *と* 毎週金曜日に動きます)
  - **ありえない日付**(`0 0 30 2 *` は決して動きません)や、黙って飛ばされる月(4 月の `31` 日)
  - **集中実行**: 今後 1 週間で同じ分に複数のジョブが始まるケース
  - ジョブのタイムゾーンでの **夏時間の空白と重複**(春の切り替え日に 02:30 のジョブは飛ばされ、秋には 01:30 が 2 回あります)
  - コマンド内のエスケープされていない `%`、構文エラー、`@reboot`、形式に合わないユーザーフィールド
  エラーがあると(`--deny-warnings` なら警告でも)終了コード 1 を返すので、CI に組み込めます。
- **`cronview calendar`** — ターミナルで 24 × 7 の週グリッドや月カレンダーとして実行回数を表示し、`--html` で複数の式を並べて比較できる単体の HTML タイムラインを作ります。
- **`cronview convert`** — cron 式を systemd の `OnCalendar=` 行に変換します。`L`、`5L`、`5#3`、日曜をまたぐ曜日範囲、OR 規則(2 行で出力)にも対応します。

## 機能

- 5 フィールドの cron、先頭に秒が付く 6 フィールド、マクロ(`@yearly`、`@annually`、`@monthly`、`@weekly`、`@daily`、`@midnight`、`@hourly`、`@reboot`)
- 月名・曜日名(`JAN`、`mon-fri`)、範囲、ステップ(`*/15`、`5/20`、`1-10/3`)、リスト、`7` = 日曜、またがる曜日範囲(`FRI-MON`)
- `L`(月末日)、`L-2`、`5L`(最終金曜日)、`5#3`(第 3 金曜日)。`W` はわかりやすいメッセージとともに拒否します。
- Vixie cron の日付規則: 両方の日付フィールドが指定されていれば、どちらか一方が一致すれば実行されます。
- `explain` は英語(`--lang en`)または韓国語(`--lang ko`)で説明し、フィールドごとの内訳、警告、次の 3 回の実行を表示します。
- `next` は `--tz`(chrono-tz の IANA 名)と `--from` に対応し、夏時間の影響を受ける実行に注記を付け、夏時間の空白で飛ばされる実行も一覧にします。
- タイムゾーンの扱い: 夏時間の空白に入る現地時刻は実行されません。重複する現地時刻は 1 回だけ実行されますが、時フィールドが `*` のジョブは重複した 1 時間にも実行されます(ワイルドカードのジョブに対する従来の cron の動作です)。

## インストール

```sh
cargo build --release
# バイナリ: target/release/cronview  (Windows では cronview.exe)
```

## 使い方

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

`--tz` を省略するとシステムのタイムゾーンを使います。`--from` はそのタイムゾーンでの `YYYY-MM-DD` または `YYYY-MM-DD HH:MM[:SS]` を受け付けます。

## ライセンス

[Apache License 2.0](LICENSE-APACHE) または [MIT License](LICENSE-MIT) のいずれかを選んで利用できます。
