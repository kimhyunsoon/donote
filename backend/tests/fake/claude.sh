#!/bin/bash
# 가짜 claude. 같은 폴더의 steps/<몇 번째 실행>.sh 를 실행하고 받은 것을 calls/ 에 적는다
dir=$(cd "$(dirname "$0")" && pwd)
if [ "$1" = auth ]; then cat "$dir/auth.json"; exit 0; fi
n=$(($(cat "$dir/count" 2>/dev/null || echo 0) + 1))
echo "$n" >"$dir/count"
printf '%s\n' "$@" >"$dir/calls/$n.args"
env >"$dir/calls/$n.env"
pwd >"$dir/calls/$n.cwd"
cat >"$dir/calls/$n.tmp"
mv "$dir/calls/$n.tmp" "$dir/calls/$n.stdin"

# 쓰는 도구 하나를 알린다: tool <도구> <사본 안의 경로>
tool() {
  printf '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"%s","input":{"file_path":"%s/%s"}}]}}\n' "$1" "$PWD" "$2"
}
result() {
  printf '{"type":"result","subtype":"success","is_error":false,"structured_output":%s}\n' "$1"
}
# 답변만
say() {
  result "{\"reply\":\"$*\",\"refs\":[],\"remove\":[],\"research\":null}"
}
# API 오류: fail <error> <status> <글>
fail() {
  printf '{"type":"assistant","message":{"content":[{"type":"text","text":"%s"}]},"error":"%s"}\n' "$3" "$1"
  printf '{"type":"result","subtype":"success","is_error":true,"api_error_status":%s,"result":"%s"}\n' "$2" "$3"
  exit 1
}
# 시험이 신호할 때까지 기다린다
hold() {
  while [ ! -e "$dir/go" ]; do sleep 0.05; done
}
printf '{"type":"system","subtype":"init"}\n'
. "$dir/steps/$n.sh"
