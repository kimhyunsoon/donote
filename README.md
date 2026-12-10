# 두노트 (donote)

블럭으로 된 페이지와 표를 여러 사람이 함께 고치고, 멘션과 리마인더를 알림으로 받고, Claude 에게 페이지 작업을 맡기는 문서 앱.

## 구조

```
 브라우저(PWA)      윈도우 데스크톱 앱(Tauri 2)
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
| `desktop/` | 윈도우 데스크톱 앱 껍데기(트레이, 토스트, 업데이트) |
| `deploy/` | docker compose, 배포 스크립트, 방화벽 |
| `assets/` | 로고와 아이콘 원본 |
