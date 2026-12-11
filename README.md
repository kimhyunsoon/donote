# 두노트 (donote)

블럭으로 된 페이지와 표를 여러 사람이 함께 고치고, 멘션과 리마인더를 알림으로 받고, Claude 에게 페이지 작업을 맡기는 문서 앱.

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
     '-- agent  Claude Code 실행기(따로 된 컨테이너)
```

| 폴더 | 내용 |
|---|---|
| `backend/` | API 서버, 문서 저장과 검사, 알림, 실행기(`agent/`) |
| `frontend/` | 화면(PC 와 모바일 틀), 편집기, 서비스 워커 |
| `desktop/` | 데스크톱 앱 껍데기(트레이, 알림, 윈도우 앱 업데이트) |
| `deploy/` | docker compose, 배포 스크립트, 방화벽 |
| `assets/` | 로고와 아이콘 원본 |

## 리눅스 데스크톱 앱

Arch 와 Hyprland(Wayland)에서 쓰는 앱이다. 새 버전을 받지 않아 `desktop/` 의 껍데기를 고치면 다시 빌드해 깐다. 화면과 서버의 변경은 배포만 하면 들어온다.

- 필요한 패키지: `webkit2gtk-4.1`, `libayatana-appindicator`, `librsvg`, `tauri-cli`
- 빌드하고 깔기: `desktop/build-linux.sh` 가 `~/.local/bin/donote`, `.desktop`, 아이콘을 깐다. 돌고 있는 앱은 다시 켜야 새 것이 된다
- 지우기: `desktop/build-linux.sh --uninstall`(로그인 같은 앱 데이터는 남는다)
- 시험 빌드: `DONOTE_TEST=1 desktop/build-linux.sh` 는 깔지 않고 `desktop/out/linux/donote` 에 둔다
- 로그인 시 실행은 앱이 정하지 않는다. Hyprland 시작 앱에 `~/.local/bin/donote --hidden` 을 넣는다
