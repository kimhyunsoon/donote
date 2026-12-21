# <img src="assets/readme/icon.svg" width="40" align="top" alt=""> donote

AI 와 함께 쓰고, AI 가 기억하는 블럭 문서

![donote 둘러보기](assets/readme/donote.gif)

donote 는 내 서버에 설치해서 쓰는 문서 앱입니다. 회원가입 없이 운영자가 만든 계정으로만 쓸 수 있고, 모든 문서는 내 서버에만 저장됩니다.

- 문서는 git 저장소의 파일로 저장되어 고친 기록이 모두 남습니다.
- 브라우저, 아이폰, 안드로이드, 윈도우, 리눅스에서 같은 화면으로 쓸 수 있습니다.
- Claude 같은 AI 를 MCP 로 연결해 문서를 읽고 고치게 할 수 있습니다.
- 멘션과 리마인더는 지금 쓰고 있는 기기로 알려 줍니다.

이 문서는 [donote 로 쓴 페이지](https://donote.sudosoon.org/#/s/8OPfhmABSfAyCogdYghBnOOq2BoUb6tZ/p_oonzdlhw)로도 볼 수 있습니다.

## 🧠 Pensieve

AI 와 일하다 보면 같은 설명을 여러 번 하게 됩니다. 커밋 메시지 규칙이나 지난번에 찾은 버그 원인 같은 것들입니다. 대화나 저장소가 바뀌면 처음부터 다시 알려 줘야 합니다.

Pensieve 는 이런 내용을 계정에 쌓아 두는 AI 용 기억 저장소입니다. claude.ai 에서도, Claude Code 에서도, 어느 저장소에서 일하든 같은 기억을 씁니다.

- AI 가 작업 전에 관련 규칙과 지난 사례를 찾아 읽습니다.
- 사용자가 정한 것과 해결한 문제는 AI 가 그때그때 기록합니다.
- 작업 폴더의 저장소로 프로젝트를 골라 그 프로젝트에 맞는 내용을 줍니다.
- 낱말로 먼저 찾고, 서버 안의 임베딩 모델로 뜻이 가까운 기억도 함께 찾습니다.
- 개인, 팀, 회사 계층으로 여럿이 같은 규칙을 나누고, 바꾸는 것은 오너가 승인합니다.
- 관리자는 Pensieve 화면의 관리에서 계정, 팀, 회사 이름을 정합니다.
- 기한이 지난 기억은 AI 가 확인해 늘리거나 고치고, 확인되지 않은 사실은 만료됩니다.
- 기억마다 출처, 근거, 검토 기한, 바뀐 이력이 남습니다.
- 사람은 AI 에게 묻고 판단하고 승인합니다. 고칠 것은 AI 에게 말하면 됩니다.

생각과 쓰는 법은 [Pensieve 문서](docs/pensieve.md)에 자세히 있습니다.

## 구조

```mermaid
flowchart LR
  subgraph client[클라이언트]
    web[브라우저, 홈 화면 앱<br/>Svelte 5]
    desk[데스크톱 앱<br/>Tauri 2]
    ai[AI<br/>claude.ai, Claude Code]
  end

  subgraph server[내 서버 Docker]
    proxy[리버스 프록시<br/>HTTPS]
    fe[donote-frontend<br/>정적 파일 :80]
    be[donote-backend<br/>Rust axum :4446]
    subgraph data[데이터 폴더]
      docs[(docs/<br/>문서 git 저장소)]
      db[(donote.db<br/>SQLite)]
      files[(files/<br/>첨부 파일)]
    end
  end

  remote[(백업 git 저장소)]
  push[브라우저 푸시 서비스]

  web --> proxy
  desk -- 서버 주소를 여는 창 --> proxy
  ai -- MCP /api/mcp --> proxy
  proxy -- /api --> be
  proxy -- 나머지 --> fe
  be -. WebSocket 바뀜 알림 .-> web
  be --> docs
  be --> db
  be --> files
  be -- 매일 백업 --> remote
  be -- 멘션, 리마인더 --> push
  push -.-> web
```

- 페이지는 `docs/` 의 파일로 저장하고, 편집이 30초 멈추면 git 커밋으로 남깁니다.
- 계정, 알림, 공유 링크, MCP 키, Pensieve 는 SQLite(`donote.db`)에 둡니다.
- 서버는 바뀐 페이지와 블럭을 WebSocket 으로 알리기만 하고, 화면이 API 로 다시 읽습니다. 동시에 고친 내용은 서버가 합칩니다.
- 화면이 열려 있으면 그 화면에 알리고, 닫혀 있으면 푸시로 보냅니다.
- 백업은 하루 한 번 문서 저장소를 원격 git 저장소로 보내고, Pensieve 는 같은 원격의 `pensieve` 브랜치에 계정별 파일로 쌓습니다.

## 기능

- **블럭 편집**: 제목, 체크박스, 리스트, 토글, 코드, 리마인더, 하위 페이지, 파일
- **표**: 숫자, 상태, 일시, 구분 열과 표, 목록, 캘린더 보기
- **함께 쓰기**: 다른 사람이 고친 내용이 바로 보이고, 동시에 고쳐도 덮어쓰지 않습니다
- **알림**: 멘션과 리마인더를 푸시 알림으로 받습니다
- **공유**: 페이지마다 로그인 없이 볼 수 있는 링크를 만들 수 있습니다
- **검색**: 페이지 이름, 본문, 표, 첨부 파일 이름으로 찾습니다

## 지원 기기

| 기기 | 설치 방법 |
|---|---|
| 데스크톱 브라우저 | 접속해서 바로 사용 |
| 아이폰, 아이패드 | 사파리에서 '홈 화면에 추가' |
| 안드로이드 | 크롬에서 '앱 설치' |
| 윈도우, 리눅스 | 데스크톱 앱 빌드 |

## 🚀 설치

리눅스 서버, Docker, 도메인, 그리고 HTTPS 를 맡을 리버스 프록시가 필요합니다.

1. 저장소를 내려받고 `deploy/docker-compose.yml` 의 환경변수 파일 경로와 데이터 폴더 경로를 서버에 맞게 고칩니다.
2. `backend/.env.example` 을 참고해 환경변수 파일을 만듭니다. 첫 계정은 `INITIAL_USERNAME`, `INITIAL_PASSWORD` 로 만들어집니다. 이 계정을 관리자로 두려면 `PENSIEVE_ALL_OWNER` 에도 같은 아이디를 적습니다. 다른 계정은 관리자가 Pensieve 화면의 관리에서 만듭니다.
3. 네트워크를 만들고 컨테이너를 띄웁니다.

   ```sh
   docker network create gateway
   docker compose -f deploy/docker-compose.yml up -d --build
   ```

4. 리버스 프록시를 `gateway` 네트워크에 연결하고, `/api` 는 backend 로, 나머지는 frontend 로 보냅니다. Caddy 를 쓴다면 다음과 같습니다.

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

| 환경변수 | 설명 |
|---|---|
| `INITIAL_USERNAME`, `INITIAL_PASSWORD` | 처음 실행할 때 만들 계정 |
| `PENSIEVE_ALL_OWNER` | 첫 관리자 계정의 아이디. 비우면 `soon`. 관리자가 한 명도 없을 때만 쓰고, 그 뒤로는 화면에서 정한 관리자를 따릅니다 |
| `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `VAPID_SUBJECT` | 푸시 알림용 키. 없으면 푸시를 보내지 않습니다 |
| `BACKUP_URL`, `BACKUP_SSH_DIR` | 문서를 매일 백업할 원격 git 저장소와 SSH 키 폴더 |

백업에는 문서와 Pensieve 만 들어갑니다. DB 와 첨부 파일은 데이터 폴더를 따로 보관해 주세요.

## 🤖 MCP

설정의 'MCP 연결' 에서 키를 만들고, 페이지와 Pensieve 에 줄 권한을 고릅니다. 키는 만들 때 한 번만 보입니다.

claude.ai 에 커스텀 커넥터를 추가하고 URL 에 `https://<도메인>/api/mcp` 를, 인증 방식은 API 키로 두고 만든 키를 넣습니다. Claude 앱과 Claude Code 가 이 커넥터 하나를 함께 쓰므로 Claude Code 에 따로 등록하지 않습니다.

Team, Enterprise 요금제에서는 키가 조직 전체에 공유되니 개인 요금제 계정에서 추가하세요.

## 데스크톱 앱

데스크톱 앱은 내 서버 주소를 여는 창입니다. 빌드하기 전에 `desktop/tauri.conf.json` 과 `desktop/capabilities/remote.json` 의 서버 주소를 내 도메인으로 바꿔 주세요.

- **윈도우**: 리눅스에서 `desktop/build-windows.sh` 로 설치 파일을 만듭니다. `desktop/release.sh` 로 서버에 올리면 설치된 앱이 알아서 업데이트합니다.
- **리눅스**: `webkit2gtk-4.1`, `libayatana-appindicator`, `librsvg`, `tauri-cli` 를 설치한 뒤 `desktop/build-linux.sh` 를 실행합니다.

## 개발

Rust, Node.js, pnpm 10 이 필요합니다.

```sh
./dev.sh    # http://localhost:4447
```

```
donote/
├── backend/            Rust(axum) 서버
│   └── src/
│       ├── docs/       문서 git 저장소, 페이지와 표 편집, 합치기
│       ├── routes/     HTTP API
│       ├── mcp/        MCP 도구와 안내 글
│       ├── pensieve/   AI 기억 저장소
│       ├── notices/    멘션, 리마인더, 푸시
│       ├── convert/    마크다운, 캘린더 변환
│       └── core/       세션, 비밀번호, DB, 웹 푸시 같은 공통 코드
├── frontend/           Svelte 5 화면과 편집기
│   └── src/
│       ├── edit/       블럭, 표, 캘린더 편집기
│       ├── shell/      설정, 검색, 트리, Pensieve 화면
│       ├── desktop/    넓은 화면 틀
│       ├── mobile/     좁은 화면 틀
│       ├── share/      공유 링크 화면
│       ├── stores/     상태
│       └── ui/         공통 부품
├── desktop/            Tauri 2 데스크톱 앱(윈도우, 리눅스 빌드와 업데이트)
├── deploy/             docker compose 와 배포 스크립트
└── dev.sh              로컬 실행(backend 4446, frontend 4447)
```

## 라이선스

[MIT](LICENSE). 함께 들어 있는 글꼴, 아이콘, 이모지는 각각의 라이선스를 따릅니다(`frontend/public/licenses/`).
