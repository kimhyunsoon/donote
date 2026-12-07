# donote

혼자 쓰는 문서 앱. 페이지는 블럭으로 이루어진다.

## 개발

```sh
./dev.sh   # backend(Rust :4446) + frontend(:4447) 동시 기동 (backend 만은 backend/dev.sh)
           # http://localhost:4447 접속
```

요청을 처리하려면 실행기를 따로 띄운다. 이 컴퓨터의 `claude` 와 그 로그인(구독)을 쓴다.

```sh
backend/agent-dev.sh   # 실행기(:4448). backend/.env 의 AGENT_TOKEN 이 필요하고, 적은 뒤에는 backend 도 다시 띄운다
```

- 초기 계정: `backend/.env` 의 `INITIAL_USERNAME` / `INITIAL_PASSWORD` (users 테이블이 비어 있을 때만 쓰인다)
- 로그인 아이디(`username`)와 화면에 보이는 이름(`name`)은 따로 있다. 이름은 처음에 아이디와 같고, 설정에서 본인 것만 바꾼다(`POST /api/auth/name`, 앞뒤 공백을 빼고 1~20자, 줄바꿈과 제어 문자 없이, '@' 로 시작하지 않으며 다른 사용자와 대소문자 구분 없이 겹치지 않음). 문서의 멘션은 사용자 번호라 이름을 바꿔도 문서는 그대로다
- 검사: `backend` 에서 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. `frontend` 에서 `pnpm build`(svelte-check 포함)

## 문서

문서는 데이터 폴더의 `docs/` git 저장소(브랜치 main)에 있다. 페이지는 `pages/<id>.jsonl`(첫 줄은 머리, 블럭 하나가 한 줄), 표는 `tables/<id>.jsonl`(첫 줄은 열, 행 하나가 한 줄)이고 예시는 `backend/tests/examples` 에 있다. 하위 페이지의 자리는 부모의 page 블럭이, 표의 자리는 하나뿐인 table 블럭이 정한다. 블럭 id 는 저장소 전체에서 하나뿐이다. 들여쓰기는 블럭의 `indent`(1~6, 0 은 적지 않음)이고, 토글과 들여 쓴 블럭의 안쪽은 바로 다음에 이어진 더 깊은 블럭이다. 앞 블럭보다 두 단계 이상 깊은 것도 저장하고 화면이 한 단계로 줄여 그린다. 글 조각은 글자, 서식 있는 글자(`{"s": 글자, "b": true, "code": true}` 에서 켠 서식만, b 는 굵게, code 는 글 속 코드), 멘션, 페이지 참조, 파일, 리마인더, 아이콘이다. 검사기가 서식이 같은 이웃 글자를 합치고 서식 없는 것은 문자열로 저장한다. code 블럭은 코드이고 `c` 에는 글자 조각만(줄바꿈과 탭 포함), `lang` 에는 언어 이름(`^[a-z0-9+#-]{1,20}$`, 없으면 적지 않음)을 그대로 둔다. 저장하는 글은 모두 `backend/src/docs/check.rs` 의 검사기를 지난다.

화면의 편집은 `POST /api/pages/:id/ops` 로 온 연산 묶음(insert, set, remove, move, send, head)이다. 묶음은 모두 저장되거나 모두 저장되지 않는다. 바꾸거나 지울 때는 보던 블럭의 해시(rev)를 함께 보내고, 다르면 409 와 지금 내용을 돌려준다. 다른 페이지가 참조하는 페이지는 지울 수 없다.

표는 같은 묶음에서 표 연산(cell, row_insert, row_remove, row_move, col_insert, col_set, col_remove, col_move)으로 고친다(`backend/src/docs/table_edit.rs`). 해시 대신 보던 값(`was`)을 보내고, 지금 값과 다르면 409 이다. 행과 열을 지울 때는 그 칸까지 견준다. 구분을 목록에서 빼면 그 구분을 쓰던 칸을 비우고, 마지막 일시 열을 지우면 블럭의 보기를 표로 바꾼다. 응답의 `tables` 는 저장하기 전과 뒤의 표 해시라서, 앞의 것이 화면이 알던 것과 다르면 다른 곳의 변경이 섞인 것이다.

받은 편집은 DB 의 `pending` 표에 바로 남기고, 화면은 커밋 위에 이것을 얹어 읽는다(`backend/src/pending.rs`). 편집이 30초 멈추거나, 페이지를 떠나거나(`/leave`), 요청을 시작하거나, 백업할 때 커밋 하나(작성자 `manual`)로 묶는다. 커밋을 만드는 나머지 경로는 `store::writer()` 로 쌓인 편집을 먼저 커밋한 뒤에만 쓴다. 다른 페이지로 옮기는 묶음은 쌓인 편집과 따로 바로 커밋한다.

마지막으로 고친 때는 그 문서를 바꾼 커밋과 쌓인 편집에서 본다. `GET /api/home` 은 모든 페이지의 앞부분과 이 때를 준다.

맨 위 페이지의 순서는 문서가 아니라 DB 의 `page_order` 에 하나 있고 모든 사용자가 같이 본다(`backend/src/order.rs`). 거기 없는 맨 위 페이지(새로 만들었거나 요청이 만든 것)는 끝에 붙는다. 페이지의 자리는 `POST /api/pages/:id/place` 로 바꾼다. 맨 위끼리는 순서만 바뀌고, 다른 페이지 안으로 넣거나 꺼내면 부모의 page 블럭과 `parent` 를 함께 바꿔 바로 커밋한다. 사용자마다 최근에 연 페이지는 `visits` 에 남는다(`GET`, `POST /api/visits`).

저장한 뒤에는 열린 화면에 소켓(`GET /api/socket`, `backend/src/socket.rs`)으로 알린다. `{"page", "blocks", "rev"}` 만 보내고 내용은 싣지 않는다. 요청의 상태나 하는 일이 바뀌면 `{"job"}`, 알림이 생기거나 읽히면 그 사용자에게만 `{"notice"}`, 사용자 이름이 바뀌면 모두에게 `{"users": true}` 를 보낸다. 페이지의 이름이나 자리가 바뀌었으면 `"tree": true` 가 붙고, 지운 페이지는 `rev` 가 null 이다. 고친 탭(`X-Tab`)에는 보내지 않는다. 로그인한 같은 출처의 화면만 이을 수 있고 세션이 끝나면 끊는다. 밀린 알림은 쌓아 두지 않고 그 기기를 끊는다. 30초마다 `{}` 를 보내 이어져 있음을 알린다. 프록시는 화면이 연 주소의 Host 를 그대로 넘겨야 한다.

저장소에 문서가 아닌 파일이 있으면 아무것도 쓰지 않는다. 옛 형식(`.md`, `.cal.json`)의 저장소는 `donote-convert` 로 바꾼다. 전후를 견준 결과가 다르면 커밋하지 않는다.

```sh
cd backend
cargo run --bin donote-convert -- <데이터 폴더>           # 견준 결과만 본다
cargo run --bin donote-convert -- <데이터 폴더> --apply   # 커밋한다
```

다른 곳에서 준비한 문서와 파일은 `donote-import` 로 넣는다(`backend/src/import.rs`). 준비한 폴더에는 `docs/pages`, `docs/tables` 의 문서, `files.json`(`[{id, name}]`)과 `files/<id>`, 맨 위 순서 `order.json`, 지금 있는 페이지를 넣을 페이지 아래로 옮기는 `moves.json`(`{페이지 id: 새 부모 id}`, 자리는 넣을 부모의 page 블럭)을 둔다. 지금 문서와 합쳐 검사기를 지나야 하고, 이미 있는 문서 경로나 파일 id, 빈 파일, 20MB 넘는 파일, 커밋을 기다리는 편집이 있으면 그만둔다. 백엔드를 끈 채로 돌린다. 넣을 때는 파일과 `files` 줄을 먼저 쓰고 커밋하며, 커밋이 실패하면 쓴 것을 지운다. 맨 위 순서는 `order.json` 다음에 원래 순서를 붙인다. 운영에서는 백엔드 이미지의 `/app/donote-import` 를 쓴다.

```sh
cd backend
cargo run --bin donote-import -- <데이터 폴더> <준비한 폴더>           # 검사하고 개수만 본다
cargo run --bin donote-import -- <데이터 폴더> <준비한 폴더> --apply   # 넣고 커밋한다
```

올린 파일은 데이터 폴더의 `files/<id>` 에 있고 이름과 종류와 이미지의 크기는 DB 의 `files` 표에 있다. 하나에 20MB 까지이고 빈 파일은 받지 않는다. 종류는 내용으로 정하고, 이미지와 PDF 만 화면에서 연다(`?save` 를 붙이면 받는다). 문서가 가리키는 파일은 지울 수 없고, 없는 파일을 가리키는 편집은 어느 파일인지와 함께 거부한다.

페이지 메뉴의 '공유'로 로그인 없이 읽는 주소(`/#/s/<토큰>`)를 켜고 끈다(DB 의 `shares`). 켤 때마다 새 토큰이고 끄면 줄을 지운다. 공유 화면은 `GET /api/share/<토큰>` 으로 그 페이지의 블럭과 표, 가리키는 페이지의 이름과 아이콘, 파일 정보, 멘션한 사람의 이름만 받는다. 위쪽 경로와 다른 페이지의 내용은 없다. 파일은 그 페이지가 지금 가리키는 것만 `GET /api/share/<토큰>/files/<id>` 로 받는다. 지운 페이지의 토큰은 열 때 지운다.

## 요청

요청 하나가 작업 하나이고 한 번에 하나씩 처리한다(`backend/src/jobs`). 텍스트 블럭의 요청은 그 블럭의 글을 서버가 읽어 시작하고, AI 창과 모바일의 요청은 글 조각을 보낸다. 문서 사본을 만들어 실행기(`donote-agent`, `backend/src/agent`)에 시키고, 결과를 검사기에 통과시킨 뒤 커밋한다(작성자 `claude`, 본문에 작업 번호). 검사 오류는 문장으로 돌려주어 고치게 한다.

처리하는 동안 문서가 바뀌었으면 블럭, 행, 칸, 열마다 id 로 합친다(`backend/src/docs/mix.rs`). 같은 곳을 다르게 바꿨으면 사용자가 고친 것을 남기고 몇 곳인지 알린다. 합친 것이 검사를 통과하지 못하거나 넣을 것이 남지 않으면 원본을 그대로 둔다. 요청을 적은 블럭은 같은 커밋에서 서버가 뺀다. 그사이 글을 고쳤으면 남기고, 답변만 있으면 건드리지 않는다. 되돌리기는 그 커밋만 거꾸로 합친 새 커밋이고, 뒤에 같은 곳이 바뀌었으면 하지 않는다.

요청 글에 직접 넣은 이미지, PDF, 글 파일(UTF-8)만 사본의 `files/` 에 복사해 읽게 한다. 다른 종류는 이름만 준다. 웹을 보는 동안에는 치우고 끝나면 사본째 지운다. 이어서 요청할 때만 앞의 대화를 잇는다.

끝난 요청은 기록만 지운다(`DELETE /api/jobs/:id`). 문서에 넣은 결과는 그대로 남고 더는 되돌릴 수 없다. 같은 대화의 다른 요청은 남아 계속 이어지고, 남은 요청이 없으면 대화도 지운다. 처리 중인 요청은 취소한 뒤에 지운다.

실행기는 claude 를 정해진 옵션으로만 실행한다. 문서를 보는 실행(Read, Write, Edit, Glob, Grep)과 웹을 보는 실행(WebSearch, WebFetch)은 따로 돈다. 문서를 지우는 도구는 없고, 응답의 `remove` 에 적힌 문서를 서버가 지운다. claude 에 주는 규칙은 `backend/agent/rules.md` 이고, 이미 시작한 대화에는 처음 규칙이 그대로 쓰인다.

`GET /api/claude` 는 Claude 를 쓸 수 있는지 알려 준다. `AGENT_TOKEN` 이 없으면 `off`, 실행기에 닿지 못하면 `unreachable`, 로그인 정보가 없거나 요청이 로그인 문제로 실패한 뒤 아직 다시 통과한 요청이 없으면 `login`(DB 의 `claude_login`), 나머지는 `ready` 다. 로그인이 만료돼도 로그인 정보는 남아 있을 수 있어 실행한 결과로도 본다.

시험(`backend/tests/jobs.rs`)은 backend 와 실행기를 실제로 띄우고 claude 만 `tests/fake/claude.sh` 로 바꾼다.

| 환경변수 | 쓰는 곳 | 기본값 |
|---|---|---|
| `AGENT_TOKEN` | 둘 다 | 없음. 없으면 요청을 처리하지 않는다 |
| `WORK_DIR` | 둘 다 | backend 는 데이터 폴더의 `work`, 실행기는 `/work` |
| `AGENT_URL` | backend | `http://127.0.0.1:4448` |
| `JOB_SECONDS` | backend | 600 |
| `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `VAPID_SUBJECT` | backend | 없음. 셋 다 있어야 푸시를 보낸다 |
| `MENTION_MS`, `PUSH_MS` | backend | 5000, 4000 |
| `COMMIT_SECONDS` | backend | 30 |
| `SOCKET_SECONDS` | backend | 30 |
| `DONOTE_MODEL` | 실행기 | `sonnet` |
| `CLAUDE_BIN`, `RULES_FILE` | 실행기 | `claude`, `/app/rules.md` |
| `BACKUP_URL` | backend | 없음. 없으면 백업하지 않는다 |
| `BACKUP_SSH_DIR` | backend | 없음. 백업용 ssh 열쇠(`id_ed25519`)와 `known_hosts` 가 있는 폴더 |

## 알림

멘션과 리마인더 둘이고 `backend/src/notices` 에 있다. 자리는 블럭 id 이거나 `표 행 열` 이라 페이지를 옮겨도 같다.

멘션은 저장하기 전과 뒤의 문서를 견줘 새로 들어간 것만 `mentions` 표에 적고, 5초 동안 그 문서를 고치지 않으면(길어도 60초) 알린다. 그 전에 지우면 알리지 않는다. 한 번 적힌 자리는 다시 알리지 않고, 블럭을 나누거나 이어서 자리만 바뀐 것과 되돌려 돌아온 것도 알리지 않는다. 바꾼 사람이 자기 자신을 부른 것도 알리지 않는다(요청 결과는 요청한 사람이 바꾼 것으로 본다).

리마인더의 예약은 따로 적지 않는다. 1분마다 지금 문서에서 마지막으로 확인한 때(`reminder_clock`)와 지금 사이의 것을 찾아 모든 사용자에게 알리고 `reminded` 에 적는다. 꺼져 있던 동안의 것은 켜질 때 한 번 나온다. 넣을 때 이미 지난 때면 알리지 않는다.

화면을 보고 있던 기기는 봤다고 답하고(`/api/notices/:id/seen`), 답이 없는 기기에만 4초 뒤 푸시를 보낸다. 실패하면 `pushes` 에 남겨 다시 보내고 404 와 410 이면 구독을 지운다. 구독은 사용자의 것이고 로그아웃하면 지운다. VAPID 열쇠는 P-256 이고 base64url 로 적는다. 열쇠를 바꾸면 기기마다 설정에서 다시 켜거나 앱을 다시 열어야 한다.

## 백업

문서 저장소의 main 을 하루 한 번(한국 시간 4시 뒤) `BACKUP_URL` 로 push 한다. 실패하면 한 시간마다 다시 하고, 상대를 덮어쓰지 않는다. 쌓인 편집을 커밋한 뒤 잠금 없이 보내므로 push 중에도 문서를 쓸 수 있다. 마지막 성공 시각은 설정 화면에 보인다. 올린 파일과 DB 는 여기에 들어가지 않는다.

## 배포

push 하면 검사 뒤 서버의 `deploy/deploy.sh` 가 바뀐 서비스만 다시 빌드한다. 처음 셋업은 `docs/server-setup.sh`, 도메인과 웹훅은 dogroo 저장소의 `gateway/` 에 있다.

| 서비스 | 네트워크 | 붙이는 폴더 |
|---|---|---|
| backend | gateway, 실행기용 | 데이터(`/data`), 문서 사본(`/work`), 백업 열쇠(`/backup`) |
| agent | 실행기용 | 문서 사본(`/work`), claude 로그인과 대화(`/claude`) |
| frontend | gateway | 없음 |

실행기 네트워크(브리지 `br-donote`)의 방화벽 규칙은 `deploy/firewall.sh` 이고 `donote-firewall` 유닛과 타이머가 적용한다.

서버의 Claude 로그인과 갱신은 `docs/claude-login.md` 에 있다.

## 화면

폭 1024px 이상은 `frontend/src/desktop`, 미만은 `frontend/src/mobile` 의 틀을 쓴다. 두 틀이 함께 쓰는 화면은 `shell/`, 부품은 `ui/`, 문서 조각은 `parts/` 에 있다.

PC 는 왼쪽 사이드 패널에 페이지 트리(`shell/tree/PageTree.svelte`)와 설정을 두고, 트리 위의 찾기 칸은 제목, 본문, 표의 칸, 파일 이름 어디에든 낱말이 든 페이지와 그 조상만 남긴다(`GET /api/search?all=1`). 트리는 하위 묶음을 한 번에 펴고 접는다. 페이지를 열면 그까지의 경로를 펴고, 그렇게 저절로 편 것은 다른 페이지로 가면 접고 사용자가 편 것은 둔다. 끄는 동안 접힌 페이지 위에 머물면 편다. 모바일은 아래 막대의 첫 버튼으로 트리와 설정이 있는 시트를 연다. 시트의 두 쪽은 위의 탭이나 좌우로 밀어 넘기고(시트 안에서는 가장자리에서 밀어도 뒤로 가지 않는다) 마지막 쪽을 기기에 둔다. 모바일 경로는 로고로 시작하고 두 칸보다 앞은 '…' 로 줄이며, 페이지 메뉴는 헤더 오른쪽의 떠 있는 버튼이다. 찾기, AI, 알림은 두 틀 모두 떠 있는 아래 막대 위에 뜨는 창이고, 모바일의 창(`mobile/Float.svelte`)은 히스토리 한 칸을 써서 뒤로 가기와 바깥 누르기로 닫히고(아래 막대의 아이콘은 그대로 눌린다) 화면 자판이 올라오면 그 위에 붙는다. 트리와 홈 카드와 페이지 메뉴의 페이지 단위 일(옮기기, 이름과 아이콘, 지우기)은 `stores/page-actions.svelte.ts` 가 맡는다. 이 탭이 바꾼 것은 소켓이 알려 주지 않으므로 바꾼 뒤 목록과 열린 페이지를 직접 다시 읽는다. 열린 페이지의 이름과 아이콘은 그 편집을 거쳐 바꾼다. 홈 보기, 넓게 보는 페이지, 트리에서 펼친 페이지는 기기에 둔다(`stores/prefs.svelte.ts`). 홈에서 만든 새 페이지와 트리에서 만든 하위 페이지는 제목과 블럭이 빈 채 떠나면 지운다.

블럭 편집은 `edit/` 에 있고 PC 와 모바일이 같은 편집기를 쓴다. 모바일은 손잡이를 쓰는 블럭에만 보이고, 누르면 블럭 메뉴(텍스트 블럭의 AI 요청도 여기 있다), 0.35초 길게 누르면 끌기다. 표의 행과 트리의 페이지도 터치는 길게 눌러 끌고, 끄는 동안 보이는 영역의 위아래 끝에서 굴린다(`edit/drag.ts`). 메뉴는 화면 자판과 아래 막대에 가리지 않게 보이는 영역 안에 뜬다. 글 칸(`edit/Line.svelte`)은 블럭마다 하나인 contenteditable 이고 안의 DOM 은 `edit/dom.ts` 가 직접 그린다. 한글 조합 중에는 엔터, 자동 변환, 메뉴 키를 처리하지 않는다. 모바일 자판은 '/' 같은 기호도 조합으로 넣으므로 조합이 끝난 뒤에도 메뉴와 변환을 본다. 본문에서 Tab 과 Shift+Tab 은 들여쓰기와 내어쓰기이고 초점을 옮기지 않는다(조합 중에 누르면 조합이 끝난 뒤에 한다). 들여 쓴 블럭의 안쪽은 옮기고 지울 때 함께 가고, 토글을 펼친 것은 기기에 둔다. 보이는 단계와 리스트의 표시(1. a. i.)는 `lib/outline.ts` 가 정한다. '- ', '1. ', 'ㅁ ', '> ' 는 리스트, 체크박스, 토글로 바뀌고 ':' 는 글 속 아이콘을 넣는다. 빈 텍스트 블럭에 ``` (뒤에 언어 이름을 이어 써도 된다)를 쓰고 빈칸이나 엔터를 치면 코드 블럭이 되고, '/' 메뉴와 블럭 메뉴의 '바꾸기' 로도 바꾼다. 코드 블럭(`parts/CodeFrame.svelte`)은 기기의 고정폭 글꼴로 줄을 접지 않고 블럭 안에서 가로로 스크롤한다. 엔터는 블럭 안의 줄바꿈이고 비어 있는 마지막 줄에서 한 번 더 치거나 Shift+엔터를 치면 아래에 텍스트 블럭을 만든다. Tab 은 공백 4칸, Shift+Tab 은 줄 앞의 공백을 4칸까지 빼고 여러 줄을 골랐으면 줄마다 한다. 안에서는 자동 변환과 메뉴를 열지 않고 붙여 넣은 것은 글자로 들어간다. 다른 블럭에 붙여 넣은 마크다운의 ``` 울타리와 HTML 의 `<pre>` 는 코드 블럭이 된다. 문법 강조는 highlight.js 로 하고 강조하는 언어와 이름은 `lib/code.svelte.ts` 에 있다. 강조 코드는 코드 블럭이 화면에 있을 때 그 언어만 불러오고, 목록에 없는 언어와 언어가 없는 코드는 'Plain' 으로 보인다. 쓰는 중의 강조는 글 칸을 다시 그릴 때 입히고(쓰기를 멈춘 뒤와 초점이 빠질 때) 한글 조합 중에는 다시 그리지 않는다. 페이지 아이콘과 글 속 아이콘은 Twemoji 컬러 이모지이고 이름(코드 포인트를 '-' 로 이은 것)이 문서에 저장된다(`icons/emoji.ts`). 예전 아이콘 이름은 비슷한 이모지로 보인다. 고르는 창은 분류마다 보이고 한국어와 영어 이름과 태그로 찾으며, 이 자료는 고를 때만 불러온다(`stores/emoji.svelte.ts`). 글 속 아이콘은 복사하면 이모지 글자가 되고, 붙여 넣은 글의 앱에 있는 이모지 글자와 `:이름:` 은 아이콘이 된다(`lib/icon-text.ts`). 표의 내용 칸(`edit/Cell.svelte`)은 고칠 때만 글 칸이 된다. 글을 고르고 Ctrl+B 를 누르면 굵게, Ctrl+E 나 Ctrl+Shift+C 를 누르면 글 속 코드를 켜고 끈다(고른 글이 모두 그 서식이면 끈다). 서식 있는 글을 이 앱 안에서 복사해 붙이면 서식이 남는다. 여러 블럭은 끌기, Shift+화살표, Shift+클릭, Ctrl+A 두 번으로 고르고 옮기기, 지우기, 복사를 함께 한다.

저장은 `stores/editor.svelte.ts` 가 화면의 블럭과 마지막으로 저장된 블럭을 견줘 다른 것만 연산으로 보낸다. 글자는 0.4초 멈추면 보낸다. 409 이면 페이지를 다시 읽어 블럭마다 합치고(`lib/merge.ts`), 같은 글을 다르게 바꿨을 때만 어느 쪽을 쓸지 고르게 한다. 보내지 못한 글은 페이지를 떠나도 메모리에 남고 연결되면 다시 보낸다.

다른 곳의 변경은 `stores/socket.svelte.ts` 가 알림으로 받고 `stores/sync.svelte.ts` 가 모아서 열린 페이지, 보내지 못한 글이 남은 페이지, 목록을 기존 API 로 다시 읽는다. 이어지거나 화면으로 돌아오면 모두 다시 읽는다. 소켓이 끊겨도 편집은 막지 않고 30초마다 다시 읽는다. 다시 읽은 것은 저장할 때와 같은 방법으로 합친다. 조합 중인 블럭은 조합이 끝난 뒤에 합치고, 글을 쓰는 중이면 저장한 뒤에 합친다. 되돌리기 기록에는 다른 곳의 변경을 얹어 되돌려도 그 변경은 남는다.

표는 블럭과 함께 편집 상태에 있고 되돌리기도 함께 한다. 저장할 연산을 만들고(`lib/table.ts`) 다른 곳의 변경과 칸마다 합치는 일(`lib/table-merge.ts`)은 화면과 떨어져 있다. 같은 칸을 다르게 고쳤거나 고치던 행과 열이 지워지면 표 위의 상자에서 고르게 한다. 정렬과 필터, 캘린더의 기준 열은 문서가 아니라 기기에 둔다(`stores/table-looks.svelte.ts`). 고치는 동안에는 보이는 행의 순서를 붙들어 둔다. 모바일의 표는 PC 와 같은 표를 가로로 굴려 보고, 캘린더는 점을 찍은 달력과 그 아래 한 줄씩의 목록이며(`edit/CalendarList.svelte`) 줄을 누르면 그 행을 시트에서 고친다.

올리는 중인 파일은 화면에만 있는 블럭(`upload`)이나 글 조각(`up`)이고 저장하는 연산에서 빠진다. 다 올라가면 같은 자리의 파일이 되어 저장된다. 올리는 일은 `stores/uploads.svelte.ts` 가 하므로 다른 페이지로 옮겨 가도 이어지고, 문서에서 빠지면 멈추고 되돌리면 다시 올린다. 연결이나 로그인이 끊기면 돌아온 뒤에 이어서 올린다.

요청은 `stores/requests.svelte.ts` 가 화면 바깥에서 들고 있다. AI 창의 지난 요청은 줄마다 메뉴(`shell/JobMenu.svelte`)에서 이어서 요청, 다시 하기, 되돌리기, 지우기를 고른다. 처리하는 블럭은 잠그고(`stores/locks.svelte.ts`) 진행을 보인다. 이 기기에서 보낸 것은 기억해 두어 새로 고치거나 다시 들어와도 결과 카드를 띄운다. 바뀐 블럭과 행은 `stores/lit.svelte.ts` 로 잠시 비춘다. 움직임의 길이와 속도는 `tokens.css` 에 있고 `lib/motion.ts` 가 읽는다. 줄이 생기고 없어지는 목록은 `lib/follow.svelte.ts` 로 옛 자리에서 옮겨 가고, 다른 기기에서 바뀐 블럭과 표의 칸은 잠시 옅게 비춘다.

Claude 를 쓸 수 없으면(`login`, `unreachable`) 아래 막대의 AI 버튼에 표시를 단다(`stores/claude.svelte.ts`). 그 버튼을 누르면 AI 창이 열리며 까닭을 토스트로 잠깐 알리고, 창에는 요청 입력 없이 지난 요청만 보인다. 블럭의 AI 버튼과 메뉴, 이어서 요청, 다시 하기도 숨기고, Ctrl Enter 는 까닭을 알리기만 한다. 들어올 때, 이 화면이 본 요청이 실패했을 때, 화면을 보는 동안 10분마다 확인하고, 다시 쓸 수 있게 되면 표시를 거둔다. 서버에 닿지 못한 확인은 Claude 의 상태로 치지 않는다.

보이는 사용자 이름은 `stores/users.svelte.ts` 의 목록이 정본이고 문서와 함께 온 이름은 목록에 없을 때만 쓴다. 이름이 바뀌었다는 소켓 알림을 받으면 목록과 열린 화면을 다시 읽는다. 글 칸 안의 멘션은 글 칸을 다시 그릴 때 바뀌므로 조합 중에는 그대로다.

사진을 크게 보는 화면(`ui/Viewer.svelte`)은 두 틀이 함께 쓰고, 열린 페이지의 사진을 블럭 순서로 모은다(`stores/viewer.svelte.ts`). 누른 썸네일 자리에서 커지고, 닫으면 보던 사진의 썸네일 자리로 돌아간다. CSP 가 같은 출처만 허용하므로 이미지는 `blob:` 이나 `data:` 로 보이지 않는다.

색과 글자 크기는 `styles/tokens.css` 에만 적는다. 구분 색의 번호는 문서에 저장되므로 순서를 바꾸지 않는다. 부품은 개발 서버의 http://localhost:4447/dev.html 에서 한꺼번에 본다(빌드에는 들어가지 않는다).

화면의 아이콘은 Phosphor duotone(MIT), 페이지 아이콘은 Twemoji(그림 CC-BY 4.0, 이름은 emojibase 와 Unicode CLDR), 글꼴은 IBM Plex Sans KR(OFL)이고 앱에 들어 있다. 라이선스는 `frontend/public/licenses` 에 있다.

## 아이콘

원본은 `assets/donote-mark.svg`(마크), `assets/donote-favicon.svg`(작은 크기용 단순판), `assets/donote-text.svg`(워드마크, Quicksand Bold)이다.

```sh
python3 assets/generate-mark.py assets
python3 ../dogroo/assets/compose-icons.py assets/donote-mark.svg '#ffffff' assets
for s in 180 192 512; do rsvg-convert -w $s assets/icon.svg -o frontend/public/icons/icon-$s.png; done
rsvg-convert -w 512 assets/icon-maskable.svg -o frontend/public/icons/icon-512-maskable.png
rsvg-convert -w 48 assets/donote-favicon.svg -o frontend/public/favicon.png
for s in 48 32 16; do rsvg-convert -w $s assets/donote-favicon.svg -o /tmp/favicon-$s.png; done
magick /tmp/favicon-48.png /tmp/favicon-32.png /tmp/favicon-16.png frontend/public/favicon.ico
cp assets/donote-mark.svg frontend/public/logo-mark.svg
sed 's/fill="#111"/fill="currentColor"/g; s/fill="#fff"/class="face"/g' assets/donote-mark.svg > frontend/src/icons/logo/mark.svg
sed 's/fill="#111111"/fill="currentColor"/' assets/donote-text.svg > frontend/src/icons/logo/text.svg
```

이모지는 `@twemoji/svg` 와 `emojibase-data` 패키지를 풀어 둔 폴더에서 만든다. 그림은 `frontend/public/emoji`, 이름은 `frontend/src/icons/emoji-names.ts` 와 `emoji-data.ts` 로 나온다.

```sh
python3 assets/generate-emoji.py <@twemoji/svg 폴더> <emojibase-data 폴더> frontend
```
