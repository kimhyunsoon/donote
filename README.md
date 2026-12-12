# 두노트 (donote)

블럭으로 된 페이지와 표를 여러 사람이 함께 고치고, 멘션과 리마인더를 알림으로 받고, 외부 AI 가 MCP 로 페이지를 읽고 고치는 문서 앱.

## 구조

```
 브라우저(PWA)      데스크톱 앱(Tauri 2, 윈도우와 리눅스)
        \            /
         gateway Caddy (TLS, dogroo 저장소의 gateway/)
          |                         |
   /api, WebSocket               나머지
          |                         |
   backend  Rust(axum, rusqlite)   frontend  Svelte 5 + Vite, Caddy 정적 서빙
     |-- 문서: git 저장소(docs/)
     |-- 사용자, 알림, 대기 편집: SQLite
     |-- Web Push
     '-- MCP 서버(/api/mcp, 계정별 키)
```

| 폴더 | 내용 |
|---|---|
| `backend/` | API 서버, 문서 저장과 검사, 알림, MCP |
| `frontend/` | 화면(PC 와 모바일 틀), 편집기, 서비스 워커 |
| `desktop/` | 데스크톱 앱 껍데기(트레이, 알림, 윈도우 앱 업데이트) |
| `deploy/` | docker compose, 배포 스크립트 |
| `assets/` | 로고와 아이콘 원본 |

## MCP 연결

외부 AI 는 `https://<donote 주소>/api/mcp` 에 계정별 키(`Authorization: Bearer <키>`)로 붙는다.

- 키 만들기: 설정의 'MCP 연결' 에서 키 만들기. 이름과 페이지, Pensieve 권한(안 씀, 읽기, 읽고 쓰기)을 고른다. 키는 만들 때 한 번만 보인다. 권한 바꾸기와 폐기도 같은 곳에서 한다
- claude.ai: 플러그인 화면에서 추가 > 커스텀 커넥터 추가. 서버 URL 에 위 주소, 로그인 방식은 API 키로 두고 키를 붙여 넣는다. 데스크톱과 모바일 앱에도 그대로 보인다. 키를 바꾸려면 커넥터를 지우고 다시 더한다. Team, Enterprise 요금제에서는 넣은 키를 조직 전원이 같이 쓰므로 개인 요금제 계정에서 더한다
- Claude Code: 키는 환경변수 `DONOTE_MCP_KEY` 로 두고, 작은따옴표 그대로 등록한다. `/mcp` 에서 연결을 확인한다

```
claude mcp add --transport http donote https://<donote 주소>/api/mcp --header 'Authorization: Bearer ${DONOTE_MCP_KEY}'
```

## 리눅스 데스크톱 앱

Arch 와 Hyprland(Wayland)에서 쓰는 앱이다. 새 버전을 받지 않아 `desktop/` 의 껍데기를 고치면 다시 빌드해 깐다. 화면과 서버의 변경은 배포만 하면 들어온다.

- 필요한 패키지: `webkit2gtk-4.1`, `libayatana-appindicator`, `librsvg`, `tauri-cli`
- 빌드하고 깔기: `desktop/build-linux.sh` 가 `~/.local/bin/donote`, `.desktop`, 아이콘을 깐다. 돌고 있는 앱은 다시 켜야 새 것이 된다
- 지우기: `desktop/build-linux.sh --uninstall`(로그인 같은 앱 데이터는 남는다)
- 시험 빌드: `DONOTE_TEST=1 desktop/build-linux.sh` 는 깔지 않고 `desktop/out/linux/donote` 에 둔다
- 로그인 시 실행은 앱이 정하지 않는다. Hyprland 시작 앱에 `~/.local/bin/donote --hidden` 을 넣는다
