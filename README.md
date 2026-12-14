<h1 align="center">두노트</h1>

<p align="center">
  내 서버에 깔아 쓰는 개인용 블럭 문서.<br>
  AI 는 MCP 로 붙고, 일하며 배운 것은 Pensieve 에 남긴다.
</p>

---

<p align="center"><img src="assets/readme/edit.gif" alt="블럭 편집"></p>

두노트는 서비스가 아니라 프로그램이다. 각자 자기 서버에 깔아 쓴다. 회원가입은 없고, 계정은 운영자가 만든다. 문서는 그 서버의 git 저장소와 SQLite 에만 있다.

- **문서는 git 의 파일이다.** 기록이 커밋으로 남고, 원하면 매일 원격 저장소로 백업한다.
- **화면은 웹 하나다.** 서버에 배포하면 모든 기기가 함께 바뀐다.
- **AI 는 밖에서 붙는다.** 서버는 언어 모델을 부르지 않는다. 쓰던 AI 를 키로 붙인다.
- **알림은 보고 있는 기기로 간다.** PC 앱을 보고 있으면 휴대폰은 조용하다.

## Pensieve

AI 에게 같은 설명을 자꾸 하게 된다. 커밋 규칙, 금요일 배포 금지, 지난달에 찾은 버그 원인. 대화나 저장소가 바뀌면 다시 말해야 한다.

Pensieve 는 이 기억을 계정에 둔다. 어느 AI, 어느 저장소에서든 같은 기억을 읽고 쓴다.

- **AI 가 읽고 쓴다.** 일을 시작하면 규칙과 사례를 먼저 읽는다. 정한 것과 해결한 것은 바로 남긴다.
- **프로젝트를 알아본다.** 작업 폴더에 맞는 규칙만 골라 준다.
- **종류가 있다.** 규칙, 사례, 경보, 프로젝트, 기술, 할 일 후보. 보안 경보는 같은 기술을 쓰는 다른 프로젝트까지 짚는다.
- **근거와 기한이 있다.** 사용자가 확인한 것과 AI 가 추론한 것을 나눈다. 기한이 지난 규칙은 쓰기 전에 다시 묻는다.
- **이력이 남는다.** 누가, 언제, 왜 바꿨는지 남는다. 사람은 열람만 한다.
- **비밀값은 막는다.** 비밀번호와 키 모양의 글은 서버가 거절한다.

## 기능

- **블럭**: 텍스트, 제목, 체크박스, 리스트, 토글, 코드, 리마인더, 하위 페이지, 파일
- **표**: 내용, 숫자, 상태, 일시, 구분 열. 표, 목록, 캘린더 보기. 정렬과 필터
- **함께 쓰기**: 계정끼리 같은 페이지를 고친다. 동시에 고쳐도 덮어쓰지 않는다
- **알림**: 멘션과 리마인더를 푸시로 받는다
- **파일**: 이미지와 PDF 는 앱에서 연다. 20MB 까지
- **공유**: 로그인 없이 읽는 주소를 페이지마다 켠다
- **찾기**: 이름, 본문, 표, 파일 이름

## 지원 기기

| 기기 | 쓰는 법 | 알림 |
|---|---|---|
| 데스크톱 브라우저 | 접속, 크롬 계열은 앱 설치 | 웹 푸시 |
| 아이폰, 아이패드 | 사파리 '홈 화면에 추가' | 웹 푸시 |
| 안드로이드 | 크롬 '앱 설치' | 웹 푸시 |
| 윈도우 | 데스크톱 앱 빌드 | 토스트, 작업 표시줄 숫자 |
| 리눅스 | 데스크톱 앱 빌드 | 데스크톱 알림, 트레이 점 |

PC 와 모바일은 배치가 다르다. 리눅스 앱은 Arch, Hyprland 에서 확인했다. macOS 는 브라우저로 쓴다.

## 설치

필요한 것: 리눅스 서버, Docker, 도메인, TLS 를 맡을 리버스 프록시.

1. 저장소를 받는다.
2. `deploy/docker-compose.yml` 의 경로를 내 서버에 맞춘다.
   - 환경변수 파일: `/etc/donote/backend.env`
   - 데이터 폴더: `/root/workspace/donote-data`
3. 환경변수 파일을 만든다. `backend/.env.example` 을 본뜬다. 첫 계정은 `INITIAL_USERNAME`, `INITIAL_PASSWORD` 로 만든다.
4. 프록시가 쓸 네트워크를 만들고 띄운다.

   ```sh
   docker network create gateway
   docker compose -f deploy/docker-compose.yml up -d --build
   ```

5. 프록시를 `gateway` 네트워크에 붙인다. `/api` 는 backend, 나머지는 frontend 로 보낸다. Host 는 그대로 넘긴다. Caddy 라면 이렇다.

   ```
   donote.example.com {
     handle /api/* {
       reverse_proxy donote-backend:4446
     }
     handle {
       reverse_proxy donote-frontend:80
     }
   }
   ```

| 환경변수 | 뜻 | 기본값 |
|---|---|---|
| `INITIAL_USERNAME`, `INITIAL_PASSWORD` | 계정이 없을 때 만들 첫 계정 | 없음 |
| `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `VAPID_SUBJECT` | 웹 푸시. 셋 다 있어야 보낸다 | 없음 |
| `BACKUP_URL` | 백업할 원격 git 저장소 | 없음(백업 안 함) |
| `BACKUP_SSH_DIR` | 백업용 `id_ed25519` 와 `known_hosts` 폴더 | 없음 |
| `COMMIT_SECONDS` | 편집이 멈춘 뒤 커밋까지(초) | 30 |
| `MENTION_MS`, `PUSH_MS` | 멘션 알림과 푸시 전 대기(밀리초) | 5000, 4000 |
| `SOCKET_SECONDS` | 화면 연결 확인 간격(초) | 30 |

백업은 매일 04시(한국 시간) 뒤 문서와 Pensieve 를 보낸다. DB 와 올린 파일은 백업하지 않으니 데이터 폴더를 따로 보관한다.

## AI 연결 (MCP)

주소는 `https://<내 도메인>/api/mcp`, 인증은 계정별 키다.

1. 설정의 'MCP 연결' 에서 키를 만든다. 페이지와 Pensieve 권한을 고른다. 키는 한 번만 보인다.
2. AI 에 등록한다.

**claude.ai**: 커스텀 커넥터를 추가한다. URL 에 위 주소, 로그인은 API 키. Team, Enterprise 요금제는 키를 조직이 함께 쓰니 개인 계정에서 더한다.

**Claude Code**: 키를 `DONOTE_MCP_KEY` 에 두고 등록한다. `/mcp` 에서 확인한다.

```sh
claude mcp add --transport http donote https://<내 도메인>/api/mcp \
  --header 'Authorization: Bearer ${DONOTE_MCP_KEY}'
```

키 범위 밖의 도구는 보이지 않는다.

## 데스크톱 앱

데스크톱 앱은 내 서버를 여는 창이다. 빌드 전에 서버 주소를 내 도메인으로 바꾼다.

- `desktop/tauri.conf.json`: 창의 `url`, updater 의 `endpoints` 와 `pubkey`
- `desktop/capabilities/remote.json`: `remote.urls`

**윈도우**: 리눅스에서 `cargo-xwin` 과 NSIS 로 교차 빌드한다. `desktop/build-windows.sh` 로 설치 파일을 만들고 `desktop/release.sh` 로 서버에 올린다. 깔린 앱이 새 판을 받는다.

**리눅스**

- 패키지: `webkit2gtk-4.1`, `libayatana-appindicator`, `librsvg`, `tauri-cli`
- 설치: `desktop/build-linux.sh`. 켜 둔 앱은 다시 켜야 바뀐다
- 제거: `desktop/build-linux.sh --uninstall`(앱 데이터는 남는다)
- 로그인 시 실행: 시작 앱에 `~/.local/bin/donote --hidden` 을 넣는다

## 개발

Rust(stable), Node.js, pnpm 10 이 필요하다.

```sh
./dev.sh          # backend(:4446)와 frontend(:4447), http://localhost:4447
```

```sh
cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cd frontend && pnpm build     # svelte-check 포함
```

| 폴더 | 내용 |
|---|---|
| `backend/` | Rust(axum). API, 문서 저장과 검사, 알림, 백업, MCP, Pensieve |
| `frontend/` | Svelte 5. 화면(PC 와 모바일), 편집기, 서비스 워커 |
| `desktop/` | Tauri 2. 트레이, 알림, 윈도우 자동 업데이트 |
| `deploy/` | docker compose, 배포 스크립트 |
| `assets/` | 아이콘 원본, README 이미지 |

## 라이선스

[MIT](LICENSE). 함께 들어 있는 글꼴과 이모지 같은 외부 자료는 각자의 라이선스를 따른다(`frontend/public/licenses/`).
