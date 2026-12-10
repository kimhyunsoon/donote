#!/usr/bin/env bash
# build-windows.sh 로 만든 운영용 설치 파일과 버전 정보를 운영 서버에 올린다.
# 서버의 ssh 이름은 desktop/.env 의 DONOTE_SSH 에서 읽는다.
# 새 exe 를 먼저 두고 latest.json 을 마지막에 바꿔서, 깔린 앱이 아직 없는 파일을 받으러 가는 일이 없게 한다.
set -euo pipefail
cd "$(dirname "$0")"

DIR=/root/workspace/donote-desktop
# 지금 버전 말고 남겨 둘 예전 버전의 수
KEEP=2

host=$(sed -n 's/^DONOTE_SSH=//p' .env 2>/dev/null | tail -1)
if [ -z "$host" ]; then
  echo "desktop/.env 에 DONOTE_SSH=<서버 ssh 이름> 을 적어 주세요."
  exit 1
fi

version=$(python3 -c 'import json; print(json.load(open("tauri.conf.json"))["version"])')
name="donote_${version}_x64-setup.exe"
for f in "out/$name" "out/$name.sig" out/latest.json; do
  if [ ! -f "$f" ]; then
    echo "$f 이 없어요. DONOTE_URL, DONOTE_TEST 없이 ./build-windows.sh 를 먼저 돌려 주세요."
    exit 1
  fi
done
python3 - "$version" "$name" <<'PY'
import json, sys
version, name = sys.argv[1:]
info = json.load(open("out/latest.json"))
sig = open(f"out/{name}.sig").read().strip()
ok = info["version"] == version and all(
    p["signature"] == sig and p["url"].endswith(f"/desktop/{name}") for p in info["platforms"].values()
)
if not ok:
    sys.exit("out/latest.json 이 지금 버전의 exe 와 맞지 않아요. ./build-windows.sh 를 다시 돌려 주세요.")
PY

if ! ssh "$host" test -d "$DIR"; then
  echo "서버에 $DIR 폴더가 없어요."
  exit 1
fi

# 받는 중인 파일을 바꾸지 않게 임시 이름으로 올린 뒤 옮긴다.
scp -q "out/$name" "$host:$DIR/.$name.part"
scp -q "out/$name.sig" "$host:$DIR/.$name.sig.part"
scp -q out/latest.json "$host:$DIR/.latest.json.part"
ssh "$host" bash -s -- "$DIR" "$name" "$KEEP" <<'SH'
set -euo pipefail
cd "$1"
name=$2
keep=$3
chmod 644 ".$name.part" ".$name.sig.part" .latest.json.part
mv -f ".$name.part" "$name"
mv -f ".$name.sig.part" "$name.sig"
cp -f "$name" .donote-setup.exe.part
mv -f .donote-setup.exe.part donote-setup.exe
mv -f .latest.json.part latest.json
for old in $(ls donote_*_x64-setup.exe | grep -vxF "$name" | sort -V | head -n "-$keep" || true); do
  rm -f "$old" "$old.sig"
done
ls -l
SH
echo "버전 $version 을 올렸어요."
