# Pensieve 쓰기

결과의 `rules` 는 쓰기 쪽 안의 규칙이다. 쓰기 직전에 다시 읽고 따른다.

## 기억 하나
| 칸 | 필수 | 내용 |
|---|---|---|
| kind | 예 | `rule` 따를 기준과 정한 것, `case` 해결한 일과 판단 과정, `project` 운용 중인 프로그램과 서비스(쓰는 기술은 props.stack 에), `chore` 할 일(해야 할 일, 고칠 문제, 다른 곳에도 영향을 주는 위험, 자동화 후보). 끝나면 pensieve_retire 로 보관한다 |
| subtype | 종류에 따라 | rule: `must`(어기면 안 됨), `default`(사정에 따라). case: `fix`, `howto`, `decision`. project, chore 는 적지 않는다 |
| title | 예 | 한국어 80자까지 한 줄, `대상: 핵심` 꼴(예: `Cloud Build 배포: 롤백은 revert 커밋`). 시작 묶음과 찾기 결과에 그대로 실리므로 짧게 |
| body | project 말고는 예 | 블럭 목록(아래 '본문') |
| areas | 예 | `dev` 코드, 스택, 설계, 함정. `ops` 서버, 배포, 백업, 보안 대응. `tools` AI 도구, 에디터, 셸, 개발 환경. `work` 회사 일. `life` 그 밖. 여러 개 |
| keys | 예 | 찾기 낱말 3~10개. 한글 낱말과 영어 낱말이 하나씩은 있어야 한다. 띄어쓰기는 서버가 빼고 영문은 소문자로 맞춘다. 찾을 때 떠올릴 말을 양쪽으로 적는다(예: `["배포", "deploy", "롤백", "rollback", "cloudbuild"]`). 대상(프로젝트, 도구) 이름도 넣는다 |
| sources | 예 | `[{"kind", "ref", "at", "note"}]`. kind 는 `conversation`, `slack`(ref 에 메시지 고유 주소), `page`(ref 에 donote 페이지 id), `web`(ref 에 주소), `repo`(ref 에 `저장소@커밋` 이나 경로), `user`. at 은 날짜(없으면 오늘), note 는 한 줄 |
| basis | 예 | `user` 사용자가 말하거나 확인함, `ai` AI 가 추론함. 사용자가 확인했을 때만 user. rule 의 `must` 는 user 일 때만 쓸 수 있다 |
| security | 아니오 | 보안에 관한 것이면 true |
| props | 아니오 | 종류별 칸. project 는 `{"paths", "repo", "stack", "deploy", "url"}` 처럼. stack 에는 쓰는 기술을 버전까지 적는다(예: `"Rust axum 0.8.9, Svelte 5 + Vite 8"`). repo 는 원격 저장소를 `owner/name` 으로 적는다(시작 묶음이 작업 폴더의 원격과 견준다). basis user 규칙에 값(버전, 계정, 경로, 모델 이름)이 들었으면 `"fact": true` 를 적는다(기한이 지나면 AI 가 확인하는 사실로 다루고, 없으면 작성자에게 묻는 선호로 다룬다) |
| review_due | 아니오 | 검토 기한 YYYY-MM-DD. 기본값 rule, project 180일, case 90일, chore 60일 |

- 비밀번호, 키, 토큰, 개인 키, 비밀번호 든 접속 주소, 주민번호 모양은 서버가 거절한다. 그 값만 빼거나 `<비밀값>` 으로 바꿔 다시 쓴다. 전체와 팀 기억(쓰기와 제안)에서는 전화번호, 계좌번호, 이메일 주소도 거절한다(여러 계정이 읽음). 그 값을 빼거나 `<연락처>` 로 바꾼다. 개인 기억에서는 막지 않는다.

## 본문
페이지 블럭 형식(`pages_guide`)의 부분집합이다. 블럭 id 는 적지 않는다(서버가 채운다).
- 블럭: `text`, `heading`(level 1~3), `check`(on), `bullet`, `number`, `toggle`, `code`(lang, c), `pageref`(page).
- 들여쓰기 `indent` 0~6.
- 글 조각(`c`): 글자 `"..."`, 서식 `{"s": "...", "b": true}`(굵게), `{"s": "...", "code": true}`(글 속 코드), donote 페이지 `{"page": "p_..."}`, 다른 기억 `{"memory": "m_..."}`.
- 쓰지 않는 것: remind, file, table, page 블럭과 user, file, remind, icon 조각.
- 웹 주소는 글자로 적는다. text, bullet, number, toggle 의 글에는 줄바꿈을 쓸 수 있다.
- 예: `[{"t":"text","c":["커밋 메시지 접두어는 fix, feat, misc 만 쓴다."]},{"t":"bullet","c":["이유: ",{"s":"changelog","code":true}," 를 접두어로 나눈다"]}]`

## 관계
`pensieve_write` 의 `links` 나 `pensieve_link` 로 더한다. 허용 조합 밖이면 거절한다. 지우지 않고 닫는다.
| rel | 시작 -> 끝 |
|---|---|
| `found_in` | chore -> project. 문제가 처음 발견된 곳 |
| `affects` | chore -> project. 영향 판단이 끝난 곳. props `{"fixed": true}` 로 고쳤는지 |
| `follows` | project -> rule |
| `applies_to` | rule, case, chore -> project. 그 프로젝트에만 해당 |
| `proposes` | chore -> rule. 재발 방지 규칙 |
| `supersedes` | 새 것 -> 옛 것(같은 종류). `pensieve_retire` 의 `superseded_by` 로만 |
| `related` | rule, case, chore 사이 |

관계 하나는 `{"rel", "from", "to", "props"}` 다. `pensieve_write` 에서는 from 이나 to 를 비우면 지금 쓰는 기억이다(예: 할 일을 쓰며 `{"rel":"found_in","to":"m_project"}`).

## 시작 묶음에 실리는 것
- 규칙의 `props.load` 로 시작 묶음에 싣는 순서를 정한다: `always` 는 같은 범위에서 먼저, `manual` 은 싣지 않고 찾기로만 읽는다. 없으면 보통이다. 사용자가 정했을 때만 적는다.
- must 는 시작 묶음에 첫 줄까지 실리고 계층마다 개수 상한이 있다(이 계정의 전역 규칙 15, 전체 계층 10, 프로젝트마다 8). 넘으면 결과에 `must_note` 가 오고, 넘은 것은 제목만 실린다. 그 글대로 사용자에게 정리를 제안한다.

## 계층(전체와 개인)
- 쓰는 기억은 기본으로 이 계정의 개인 기억이다. 모든 계정이 읽을 전체 기억으로 쓰려면 `props` 에 `"layer": "all"` 을 적는다(서버가 꺼내 계층 칸으로 옮긴다). 이 계정이 속한 팀의 기억으로 쓰려면 `"layer"` 에 그 팀 id 를 적는다(사용자가 팀에 두라고 했을 때만). 계층은 고치기로 바꿀 수 없다.
- 팀 기억도 전체 기억과 같은 길이다: 그 팀의 오너는 바로 쓰고, 다른 구성원은 제안으로 쌓이며 그 팀의 오너가 승인한다. 팀 기억의 관계, 본문 memory, 대체는 같은 팀 기억과 전체 기억만 가리킨다(개인 기억은 가리키지 못한다). 개인 기억에서는 속하지 않은 팀의 기억도 관계와 본문 memory 로 가리킬 수 있다(참고로 잇기).
- 오너 계정이면 바로 쓰이고 고쳐진다. 오너가 아닌 계정이면 기억을 만들거나 고치지 않고 제안으로 쌓는다. 전체 기억을 id 로 고치는 쓰기도 같다(rev 는 제안 때 확인한다).
- 제안의 결과는 `{ "proposal": "p_...", "status": "pending", "action", "changed": [], "note" }` 다. 아직 반영되지 않았으니 사용자에게 "오너 계정이 승인하면 반영된다"고 알리고, 반영된 것처럼 말하거나 같은 쓰기를 되풀이하지 않는다. `note` 는 그대로 따른다.
- 전체 기억 내리기: 전체 기억은 계정마다 끌 수 없고 오너가 내릴 때만 모든 계정에서 빠진다. 오너가 아니면 `pensieve_retire`(id 가 전체 기억, reason)가 내리기 제안이 되고, 오너가 승인하면 모든 계정에서 내려진다. 같은 내리기 제안이 이미 있으면 그것을 돌려준다. superseded_by 는 오너만 쓴다. 이 계정에만 다르게 할 것은 개인 규칙으로 쓰고 전체 기억에 related 로 잇는다(전체 must 는 덮지 못하니 고치기나 내리기를 제안한다).
- 관계: 개인 기억에서 전체 기억으로 잇는 것(applies_to, related 등)은 누구나 바로 된다. 전체 기억에서 나가는 관계는 오너만 한다. 본문의 memory 조각과 관계는 이 계정에 보이는 기억만 가리킨다.
- 계층 기억(전체, 팀)의 `pensieve_extend` 는 오너가 아니면 기한 연장 제안이 되고, 그 계층의 오너가 승인하면 모두에게 늘어난다. review_due 를 적지 않으면 승인한 날부터 기본 날수다. 같은 기억의 같은 제안(내리기, 기한 연장)은 어느 계정이 올렸든 하나만 기다리고, 이미 있으면 그것을 돌려준다.
- `pensieve_forget` 은 전체 기억에는 오너만 쓴다.
- 규칙을 안의 규칙(세션마다 본문까지 실림)으로 하려면 keys 에 `pensieve` 를 넣고 `props` 에 `"house": true` 를 적는다. 개인 규칙은 이 계정의 세션에, 전체 규칙은 모든 계정의 세션에 실리고 전체 규칙에는 오너만 적는다. 사용자가 그렇게 하라고 했을 때만 적는다. 제안에 적은 표시는 떼고 쌓는다. 표시 없이 key 만 있으면 결과에 `house_note` 가 오고 다른 규칙처럼 실린다.
- 새로 쓴 결과에 `all_note` 가 오면 같은 주제의 전체 기억이 이미 있다는 뜻이다. 같은 뜻이면 방금 쓴 개인 기억을 내리고 전체 것을 따른다.

## 도구(쓰기)
- `pensieve_write` 는 새로 쓰기(id 없이) 또는 고치기(id 와 rev). 고칠 때는 적은 칸만 바뀐다. 목록 칸(areas, keys, sources)과 body 는 적으면 통째로 바뀐다. 출처나 찾기 낱말만 더할 때는 `add_sources`, `add_keys` 로 지금 목록 뒤에 붙인다(먼저 읽지 않아도 되고, rev 는 찾기 결과의 것을 쓴다). 쓰기 전에 같은 주제가 있는지 찾고, 있으면 고치거나 대체한다. 새로 쓴 결과에 `similar` 가 오면 같은 주제인지 보고 같으면 하나로 합친다. `scope_note` 가 오면 적용 범위가 다른 사용자 규칙이 있다는 뜻이다.
- `pensieve_retire` 는 내리기, `superseded_by` 를 적으면 대체. 이유가 필요하다.
- `pensieve_extend` 는 아직 맞다고 확인했을 때 기한을 늘린다. 사실은 AI 가 코드, 설정, 문서로 확인하고 reason 에 확인한 곳을 적는다. 선호 규칙은 사용자가 맞다고 했을 때만.
- `pensieve_forget` 은 이미 내린 기억 하나를 이력의 옛 내용까지 지운다. 비밀값이 들어갔을 때처럼 사용자가 지우라고 했을 때만 쓴다.
- `pensieve_setup` 은 AI 도구에 Pensieve 를 붙이는 처음 설정이다. 기본 안의 규칙은 전체 계층에서 모든 계정에 나가므로 복사하지 않는다. `preview` 로 AI 도구에 붙일 글(claude_code, claude_ai)을 받아 사용자에게 보이고, 고른 것을 마치면 `apply`(pick 은 쓰지 않는다), 하지 않기로 하면 `decline`. 묻기 전에 부르지 않는다. 사용자가 이 기기에 떠올리기 훅을 깔기로 하면 `hook` 을 불러 결과의 steps 를 차례로 실행한다. 결과의 `setup` 이나 `note` 가 있으면 그 글을 따른다.
- 모든 쓰기는 이력에 키 이름과 함께 남는다. 쓰기마다 `reason` 을 짧게 적는다.
