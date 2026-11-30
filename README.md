# donote

혼자 쓰는 문서 앱. 문서는 보기만 하고, 고치는 일은 프롬프트로 시킨다.

## 개발

```sh
./dev.sh   # backend(Rust :4446) + frontend(:4447) 동시 기동 (backend 만은 backend/dev.sh)
           # http://localhost:4447 접속
```

- 초기 계정: `backend/.env` 의 `INITIAL_USERNAME` / `INITIAL_PASSWORD` (users 테이블이 비어 있을 때만 쓰인다)
- 검사: `backend` 에서 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. `frontend` 에서 `pnpm build`(svelte-check 포함)

## 문서

문서는 데이터 폴더의 `docs/` git 저장소(브랜치 main)에 있다. 마크다운(`*.md`), 표(`*.table.json`), 일정(`*.cal.json`) 세 가지이고, 예시는 `backend/tests/examples` 에 있다. 저장하는 글은 모두 `backend/src/docs/check.rs` 의 검사기를 지난다. 화면은 작업 폴더가 아니라 커밋을 읽는다.

체크박스, 표의 check/select/multi/file 칸, 일정의 상태와 끝, 마크다운에 파일 붙이기만 화면에서 바로 바꾼다. 보던 내용의 해시(rev)가 다르면 409 이고, 수정 하나가 커밋 하나(작성자 `manual`)다. 화면은 `stores/edits.svelte.ts` 의 줄에 세워 한 번에 하나씩 보내고, 저장되기 전까지는 받은 문서 위에 얹어 보인다.

올린 파일은 데이터 폴더의 `files/<id>` 에 있고 이름과 종류는 DB 의 `files` 표에 있다. 종류는 내용으로 정하고, 이미지와 PDF 만 화면에서 연다. 문서가 가리키는 파일은 지울 수 없다.

## 화면

폭 1024px 이상은 `frontend/src/desktop`, 미만은 `frontend/src/mobile` 의 틀을 쓴다. 두 틀은 주소, `stores/`, `lib/`, `parts/` 만 함께 쓴다.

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
rsvg-convert -w 406 assets/donote-text.svg | magick - -define webp:lossless=true frontend/public/logo-text.webp
```
