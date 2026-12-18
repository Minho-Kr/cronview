# Monetization — cronview

## English

**Who pays:** DevOps/SRE engineers, backend developers and small platform teams who run cron or systemd timers in production, and companies that want crontab checks in CI.

**Model:** free CLI (explain, next, calendar, convert, lint) to build trust and reach; a paid **cronview Pro** licence sold as a one-time purchase (for example on Gumroad or itch.io), plus a team licence for CI use. GitHub Sponsors as an extra channel. Any store or payment fee must be checked on the platform before launch.

**Suggested price:** Pro personal one-time USD 19; team/CI licence USD 99 per year per organisation (adjust after the first users).

**Pro ideas:**
1. Fleet lint: scan many servers' crontabs and `/etc/cron.d` (via files collected by the user) and report collisions across hosts, with SARIF/JSON output for code-scanning dashboards.
2. Desktop GUI / VS Code extension: hover any cron line to see the explanation, next runs and DST warnings.
3. Converters to and from Kubernetes CronJob, GitHub Actions `schedule:`, AWS EventBridge and Quartz, with a semantic diff ("these two schedules differ on 3 days next year").

**To do before launch (your steps):**
- [ ] Create the private GitHub repo and push the bundle.
- [ ] Build release binaries for Windows, macOS and Linux and test on each.
- [ ] Decide the store (Gumroad / itch.io / other), check its current fees and tax handling.
- [ ] Write a short landing page with the lint and calendar screenshots.
- [ ] Decide how Pro features are licensed (key file or separate build).
- [ ] Review third-party licences (all MIT/Apache-2.0) and add a NOTICE list to the release.

## 한국어

**누가 돈을 내나요:** 운영 환경에서 cron이나 systemd 타이머를 쓰는 DevOps/SRE 엔지니어, 백엔드 개발자, 작은 플랫폼 팀, 그리고 CI에서 crontab 검사를 원하는 회사예요.

**모델:** 신뢰와 사용자 확보를 위해 CLI(explain, next, calendar, convert, lint)는 무료로 두고, 유료 **cronview Pro** 라이선스를 일회성 구매로 판매해요(예: Gumroad, itch.io). CI용 팀 라이선스도 추가하고, GitHub Sponsors도 보조 채널로 써요. 스토어나 결제 수수료는 출시 전에 해당 플랫폼에서 반드시 확인해야 해요.

**권장 가격:** Pro 개인 일회성 19달러, 팀/CI 라이선스는 조직당 연 99달러 (첫 사용자 반응을 보고 조정하세요).

**Pro 아이디어:**
1. 여러 서버 일괄 lint: 사용자가 모은 여러 서버의 crontab과 `/etc/cron.d`를 검사해 서버 간 충돌을 보고하고, 코드 스캐닝 대시보드용 SARIF/JSON으로 출력해요.
2. 데스크톱 GUI / VS Code 확장: cron 줄에 마우스를 올리면 설명, 다음 실행, 서머타임 경고를 보여 줘요.
3. Kubernetes CronJob, GitHub Actions `schedule:`, AWS EventBridge, Quartz와 서로 변환하고, 의미 비교("두 일정은 내년에 3일이 달라요")를 제공해요.

**출시 전 할 일 (직접 하실 일):**
- [ ] 비공개 GitHub 저장소를 만들고 번들을 푸시하기
- [ ] Windows, macOS, Linux용 릴리스 바이너리를 빌드하고 각각 테스트하기
- [ ] 판매처(Gumroad / itch.io / 기타)를 정하고 현재 수수료와 세금 처리 방식을 확인하기
- [ ] lint와 calendar 스크린샷이 들어간 짧은 소개 페이지 만들기
- [ ] Pro 기능의 라이선스 방식(키 파일 또는 별도 빌드) 정하기
- [ ] 서드파티 라이선스(모두 MIT/Apache-2.0)를 검토하고 릴리스에 NOTICE 목록 넣기
