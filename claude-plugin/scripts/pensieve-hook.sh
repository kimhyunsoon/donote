#!/bin/sh
# Pensieve 떠올리기 훅. Bash 가 실패하거나 출력에 오류 모양이 있으면 명령과 오류 글을 가려 donote 에 보내고,
# 맞는 기억의 제목을 맥락에 넣는다. 세션을 시작하면 작업 폴더의 원격 저장소와 실행 환경을 알리고, 세션을 열거나 대화가 압축된 뒤에는 시작 묶음을 싣는다.
# 기기에 따로 깔 것이 없도록 sh, sed, grep, curl 만 쓴다(맥, 리눅스, 윈도우의 Git Bash 에 있다).
# 어떤 경우에도 명령 결과와 세션을 바꾸지 않도록 항상 0 으로 끝나고, 실패하면 아무것도 내지 않는다.

DEFAULT_URL='https://donote.sudosoon.org'
# Claude Code 의 Bash 출력은 이보다 작다. 더 크면 보내지 않는다
INPUT_MAX=524288
PAUSE_FILE="${TMPDIR:-/tmp}/pensieve-hook-pause"

key="${CLAUDE_PLUGIN_OPTION_KEY:-$DONOTE_HOOK_KEY}"
base="${CLAUDE_PLUGIN_OPTION_URL:-${DONOTE_URL:-$DEFAULT_URL}}"
base="${base%/}"
[ -n "$key" ] || exit 0
command -v curl >/dev/null 2>&1 || exit 0
# 키가 거절되면 10분 동안 서버를 부르지 않는다
if [ -f "$PAUSE_FILE" ] && [ -n "$(find "$PAUSE_FILE" -mmin -10 2>/dev/null)" ]; then
  exit 0
fi

input=$(head -c "$INPUT_MAX" | tr -d '\r\n')
[ "${#input}" -lt "$INPUT_MAX" ] || exit 0

# 훅 입력은 한 줄 JSON 이다. 글 칸 하나를 꺼낸다(JSON 이스케이프는 그대로 둔다)
field() {
  printf '%s' "$input" | sed -nE 's/.*"'"$1"'" *: *"(([^"\\]|\\.)*)".*/\1/p' | head -n 1
}

# 세션 id 는 같은 세션을 가리는 데만 쓰므로 해시로 바꿔 보낸다
hashed() {
  h=$(printf '%s' "$1" | { sha256sum 2>/dev/null || shasum -a 256 2>/dev/null || cksum; } | cut -c1-32 | tr -d ' ')
  printf '%s' "${h:-x}"
}

# 보내기 전에 비밀값 모양을 가린다. 값은 JSON 글 안이므로 공백, 따옴표, 역슬래시에서 멈춰 JSON 을 깨지 않는다
mask() {
  V='[^[:space:]"\\]'
  sed -E \
    -e 's#-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----([A-Za-z0-9+/= ]|\\n)*#***#g' \
    -e 's#(sk-[A-Za-z0-9_-]{20,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|glpat-[A-Za-z0-9_-]{20,}|xox[abprs]-[A-Za-z0-9-]{10,}|AIza[0-9A-Za-z_-]{30,}|dn_[0-9A-Za-z]{30,})#***#g' \
    -e 's#(AKIA|ASIA)[0-9A-Z]{16}#***#g' \
    -e 's#eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}#***#g' \
    -e 's#([Bb]earer|BEARER|[Bb]asic|BASIC|[Tt]oken|TOKEN) +[A-Za-z0-9._~+/=-]{8,}#\1 ***#g' \
    -e 's#([A-Za-z][A-Za-z0-9+.-]*://)[^/[:space:]:@"\\]+:[^@[:space:]"\\]+@#\1***@#g' \
    -e 's#([A-Za-z0-9_]*([Tt][Oo][Kk][Ee][Nn]|[Ss][Ee][Cc][Rr][Ee][Tt]|[Pp][Aa][Ss][Ss]|[Aa][Pp][Ii]_?[Kk][Ee][Yy]|[Pp][Rr][Ii][Vv][Aa][Tt][Ee]_?[Kk][Ee][Yy]|[Aa][Cc][Cc][Ee][Ss][Ss]_?[Kk][Ee][Yy]|[Cc][Rr][Ee][Dd][Ee][Nn][Tt][Ii][Aa][Ll])[A-Za-z0-9_]*)( *[=:] *)(\\"|'"'"')?'"$V"'+#\1\3\4***#g' \
    -e 's#(--?([Pp]assword|[Pp]asswd|[Tt]oken|[Ss]ecret|[Aa]pi-?[Kk]ey|[Kk]ey)[= ])(\\"|'"'"')?'"$V"'+#\1\3***#g' \
    -e 's#((^|[[:space:]])-u *|--user[= ])(\\"|'"'"')?[^[:space:]:"\\]+:'"$V"'+#\1\3***#g' \
    -e 's#(([Xx]-)?[A-Za-z-]*([Aa][Pp][Ii]-?[Kk][Ee][Yy]|[Aa]uth[A-Za-z-]*|[Tt]oken|[Ss]ecret|[Cc]ookie) *: *)'"$V"'+#\1***#g' \
    -e 's#([[:space:]]-p)'"$V"'+#\1***#g' \
    -e 's#[0-9]{6}-[1-4][0-9]{6}#***#g' \
    -e 's#[A-Za-z0-9+/_-]{40,}={0,2}#***#g'
}

event=$(field hook_event_name)
session=$(hashed "$(field session_id)")
case "$event" in
  SessionStart)
    source=$(field source)
    case "$source" in startup | resume | clear | compact | fork) ;; *) exit 0 ;; esac
    home=$(printf '%s' "$HOME" | sed 's/\\/\\\\/g')
    tilde() {
      case "$1" in
        "$home") printf '~' ;;
        "$home"/*) printf '~%s' "${1#"$home"}" ;;
        *) printf '%s' "$1" ;;
      esac
    }
    cwd=$(field cwd)
    # 작업 폴더의 git 최상위와 원격 저장소(owner/name 만)
    dir=''
    repo=''
    if command -v git >/dev/null 2>&1; then
      at="$cwd"
      [ -d "$at" ] || at=.
      top=$(git -C "$at" rev-parse --show-toplevel 2>/dev/null)
      if [ -n "$top" ]; then
        name=$(git -C "$at" remote 2>/dev/null | grep -x origin || git -C "$at" remote 2>/dev/null | head -n 1)
        url=''
        [ -z "$name" ] || url=$(git -C "$at" remote get-url "$name" 2>/dev/null)
        repo=$(printf '%s' "$url" | sed -E -e 's#/+$##' -e 's#\.git$##' -e 's#.*[/:]([A-Za-z0-9._-]+/[A-Za-z0-9._-]+)$#\1#' | grep -E '^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$')
        dir=$(tilde "$top" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
      fi
    fi
    cwd=$(tilde "$cwd")
    # 이어 가거나 갈라진 세션은 알릴 폴더가 있을 때만 부른다
    case "$source" in resume | fork) [ -n "$dir" ] || exit 0 ;; esac
    # 실행 환경. 묶음을 실을 세션인지는 서버가 고른다
    entry=$(printf '%s' "$CLAUDE_CODE_ENTRYPOINT" | tr -cd 'A-Za-z0-9_-' | cut -c1-40)
    attended=$(printf '%s' "$CLAUDE_CODE_SESSION_ATTENDED" | tr -cd '01' | cut -c1-1)
    body='{"hook_event_name":"SessionStart","source":"'"$source"'","session_id":"'"$session"'","cwd":"'"$cwd"'","entry":"'"$entry"'","attended":"'"$attended"'"'
    [ -z "$dir" ] || body="$body"',"dir":"'"$dir"'","repo":"'"$repo"'"'
    body="$body}"
    ;;
  PostToolUse | PostToolUseFailure)
    [ "$(field tool_name)" = Bash ] || exit 0
    case "$input" in *'"is_interrupt":true'*) exit 0 ;; esac
    if [ "$event" = PostToolUse ]; then
      # 성공으로 끝난 명령은 출력에 오류 모양이 있을 때만 보낸다. 서버가 같은 것을 다시 본다
      resp="${input#*\"tool_response\"}"
      [ "$resp" != "$input" ] || exit 0
      printf '%s' "$resp" | grep -Eq 'HTTP [45][0-9][0-9]|status\\?"? *: *\\?"?[45][0-9][0-9]|GraphQL:|Permission denied|command not found|No such file or directory|(\\n|":")(fatal:|error(\[|:)|ERROR|Killed)|Traceback \(most recent|panicked at|Could not resolve|ERR_[A-Z_]{4,}|Connection refused|EACCES|ENOENT|ECONNREFUSED|Segmentation fault' || exit 0
    fi
    # 서버에 쓰이지 않는 경로 칸은 비우고, 세션 id 는 해시로 바꾼다
    body=$(printf '%s' "$input" | sed -E \
      -e 's/"(transcript_path|cwd)" *: *"([^"\\]|\\.)*"/"\1":""/g' \
      -e 's/"session_id" *: *"([^"\\]|\\.)*"/"session_id":"'"$session"'"/' | mask)
    ;;
  *) exit 0 ;;
esac

tmp=$(mktemp 2>/dev/null) || exit 0
out=$(mktemp 2>/dev/null) || { rm -f "$tmp"; exit 0; }
trap 'rm -f "$tmp" "$out"' EXIT
printf '%s' "$body" >"$tmp"
# 키는 명령줄에 보이지 않도록 설정으로 넘긴다
code=$(printf 'header = "Authorization: Bearer %s"\n' "$key" |
  curl -s -K - -o "$out" -w '%{http_code}' --connect-timeout 1 --max-time 2 \
    -H 'content-type: application/json' --data-binary @"$tmp" "$base/api/mcp/hook" 2>/dev/null)
case "$code" in
  401 | 403) : >"$PAUSE_FILE" 2>/dev/null ;;
  200) grep -q '"hookSpecificOutput"' "$out" 2>/dev/null && cat "$out" ;;
esac
exit 0
