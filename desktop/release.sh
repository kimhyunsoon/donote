#!/usr/bin/env bash
# 운영용 설치 파일과 버전 정보를 운영 서버에 올린다.
#   (인자 없음)  build-windows.sh 로 만든 윈도우 것
#   --macos      build-macos.sh 로 만든 맥 것
# 서버의 ssh 이름은 desktop/.env 의 DONOTE_SSH 에서 읽는다.
# 새 파일을 먼저 두고 버전 정보를 마지막에 바꿔서, 깔린 앱이 아직 없는 파일을 받으러 가는 일이 없게 한다.
set -euo pipefail
cd "$(dirname "$0")"

DIR=/root/workspace/donote-desktop
# 지금 버전 말고 남겨 둘 예전 버전의 수
KEEP=2

os=windows
for arg in "$@"; do
  case "$arg" in
    --macos) os=macos ;;
    *) echo "모르는 인자예요: $arg"; exit 1 ;;
  esac
done

host=$(sed -n 's/^DONOTE_SSH=//p' .env 2>/dev/null | tail -1)
if [ -z "$host" ]; then
  echo "desktop/.env 에 DONOTE_SSH=<서버 ssh 이름> 을 적어 주세요."
  exit 1
fi

version=$(python3 -c 'import json; print(json.load(open("tauri.conf.json"))["version"])')
if [ "$os" = windows ]; then
  src=out
  name="donote_${version}_x64-setup.exe"
  update="$name"
  info=latest.json
  fixed=donote-setup.exe
  build=./build-windows.sh
  pattern='donote_*_x64-setup.exe'
else
  src=out/macos
  name="donote_${version}_aarch64.dmg"
  update="donote_${version}_aarch64.app.tar.gz"
  info=latest-macos.json
  fixed=donote.dmg
  build=./build-macos.sh
  pattern='donote_*_aarch64.dmg'
fi

for f in "$src/$name" "$src/$update" "$src/$update.sig" "$src/$info"; do
  if [ ! -f "$f" ]; then
    echo "$f 이 없어요. DONOTE_URL, DONOTE_TEST 없이 $build 를 먼저 돌려 주세요."
    exit 1
  fi
done
python3 - "$version" "$src" "$update" "$info" <<'PY'
import json, sys
version, src, update, info = sys.argv[1:]
data = json.load(open(f"{src}/{info}"))
sig = open(f"{src}/{update}.sig").read().strip()
ok = data["version"] == version and all(
    p["signature"] == sig and p["url"].endswith(f"/desktop/{update}") for p in data["platforms"].values()
)
if not ok:
    sys.exit(f"{src}/{info} 이 지금 버전의 파일과 맞지 않아요. 빌드를 다시 돌려 주세요.")
PY

if ! ssh "$host" test -d "$DIR"; then
  echo "서버에 $DIR 폴더가 없어요."
  exit 1
fi

# 받는 중인 파일을 바꾸지 않게 임시 이름으로 올린 뒤 옮긴다.
files=("$name")
if [ "$update" != "$name" ]; then
  files+=("$update")
fi
files+=("$update.sig" "$info")
for f in "${files[@]}"; do
  scp -q "$src/$f" "$host:$DIR/.$f.part"
done
ssh "$host" bash -s -- "$DIR" "$name" "$update" "$info" "$fixed" "$pattern" "$KEEP" <<'SH'
set -euo pipefail
cd "$1"
name=$2
update=$3
info=$4
fixed=$5
pattern=$6
keep=$7
for f in "$name" "$update" "$update.sig"; do
  if [ -f ".$f.part" ]; then
    chmod 644 ".$f.part"
    mv -f ".$f.part" "$f"
  fi
done
cp -f "$name" ".$fixed.part"
mv -f ".$fixed.part" "$fixed"
chmod 644 ".$info.part"
mv -f ".$info.part" "$info"
for old in $(ls $pattern | grep -vxF "$name" | sort -V | head -n "-$keep" || true); do
  base=${old%.dmg}
  rm -f "$old" "$old.sig" "$base.app.tar.gz" "$base.app.tar.gz.sig"
done
ls -l
SH
echo "$os 버전 $version 을 올렸어요."
