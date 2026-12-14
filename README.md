<h1 align="center">두노트</h1>

<p align="center">
  AI 와 함께 쓰고, AI 가 기억하는 블럭 문서
</p>

---

<p align="center"><img src="assets/readme/donote.gif" alt="두노트 둘러보기"></p>

두노트는 내 서버에 설치해서 쓰는 문서 앱입니다. 회원가입 없이 운영자가 만든 계정으로만 쓸 수 있고, 모든 문서는 내 서버에만 저장됩니다.

- 문서는 git 저장소의 파일로 저장되어 고친 기록이 모두 남습니다.
- 브라우저, 아이폰, 안드로이드, 윈도우, 리눅스에서 같은 화면으로 쓸 수 있습니다.
- Claude 같은 AI 를 MCP 로 연결해 문서를 읽고 고치게 할 수 있습니다.
- 멘션과 리마인더는 지금 쓰고 있는 기기로 알려 줍니다.

이 문서는 [두노트로 쓴 페이지](https://donote.sudosoon.org/#/s/4J9BIPHi618ZGdY79kDTpsj8AAzTn8Ih)로도 볼 수 있습니다.

## Pensieve

AI 와 일하다 보면 같은 설명을 여러 번 하게 됩니다. 커밋 메시지 규칙이나 지난번에 찾은 버그 원인 같은 것들입니다. 대화나 저장소가 바뀌면 처음부터 다시 알려 줘야 합니다.

Pensieve 는 이런 내용을 계정에 쌓아 두는 AI 용 기억 저장소입니다. claude.ai 에서도, Claude Code 에서도, 어느 저장소에서 일하든 같은 기억을 씁니다.

- AI 가 작업 전에 관련 규칙과 지난 사례를 찾아 읽습니다.
- 사용자가 정한 것과 해결한 문제는 AI 가 그때그때 기록합니다.
- 작업 폴더를 알려 주면 그 프로젝트에 맞는 내용만 골라 줍니다.
- 기억마다 출처, 근거, 검토 기한, 바뀐 이력이 남습니다.
- 사람은 화면에서 읽기만 하고, 고칠 것은 AI 에게 말하면 됩니다.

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

## 설치

리눅스 서버, Docker, 도메인, 그리고 HTTPS 를 맡을 리버스 프록시가 필요합니다.

1. 저장소를 내려받고 `deploy/docker-compose.yml` 의 환경변수 파일 경로와 데이터 폴더 경로를 서버에 맞게 고칩니다.
2. `backend/.env.example` 을 참고해 환경변수 파일을 만듭니다. 첫 계정은 `INITIAL_USERNAME`, `INITIAL_PASSWORD` 로 만들어집니다.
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
| `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `VAPID_SUBJECT` | 푸시 알림용 키. 없으면 푸시를 보내지 않습니다 |
| `BACKUP_URL`, `BACKUP_SSH_DIR` | 문서를 매일 백업할 원격 git 저장소와 SSH 키 폴더 |

백업에는 문서와 Pensieve 만 들어갑니다. DB 와 첨부 파일은 데이터 폴더를 따로 보관해 주세요.

## AI 연결 (MCP)

설정의 'MCP 연결' 에서 키를 만들고, 페이지와 Pensieve 에 줄 권한을 고릅니다. 키는 만들 때 한 번만 보입니다.

**claude.ai**: 커스텀 커넥터를 추가하고 URL 에 `https://<도메인>/api/mcp` 를, 인증 방식은 API 키로 두고 만든 키를 넣습니다. Team, Enterprise 요금제에서는 키가 조직 전체에 공유되니 개인 요금제 계정에서 추가하세요.

**Claude Code**: 키를 환경변수 `DONOTE_MCP_KEY` 에 넣고 다음처럼 등록합니다.

```sh
claude mcp add --transport http donote https://<도메인>/api/mcp \
  --header 'Authorization: Bearer ${DONOTE_MCP_KEY}'
```

## 데스크톱 앱

데스크톱 앱은 내 서버 주소를 여는 창입니다. 빌드하기 전에 `desktop/tauri.conf.json` 과 `desktop/capabilities/remote.json` 의 서버 주소를 내 도메인으로 바꿔 주세요.

- **윈도우**: 리눅스에서 `desktop/build-windows.sh` 로 설치 파일을 만듭니다. `desktop/release.sh` 로 서버에 올리면 설치된 앱이 알아서 업데이트합니다.
- **리눅스**: `webkit2gtk-4.1`, `libayatana-appindicator`, `librsvg`, `tauri-cli` 를 설치한 뒤 `desktop/build-linux.sh` 를 실행합니다.

## 개발

Rust, Node.js, pnpm 10 이 필요합니다.

```sh
./dev.sh    # http://localhost:4447
```

| 폴더 | 내용 |
|---|---|
| `backend/` | Rust(axum) 서버. API, 문서 저장, 알림, MCP, Pensieve |
| `frontend/` | Svelte 5 화면과 편집기 |
| `desktop/` | Tauri 2 데스크톱 앱 |
| `deploy/` | docker compose 와 배포 스크립트 |

## 라이선스

[MIT](LICENSE). 함께 들어 있는 글꼴, 아이콘, 이모지는 각각의 라이선스를 따릅니다(`frontend/public/licenses/`).
