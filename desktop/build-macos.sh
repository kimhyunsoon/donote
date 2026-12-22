#!/usr/bin/env bash
# 맥 앱(Apple Silicon)을 맥에서 빌드해 desktop/out/macos/ 로 가져온다. 이 노트북에서 돌린다.
# 맥의 ssh 이름은 desktop/.env 의 DONOTE_MAC_SSH 에서 읽는다. 맥에는 rustup 과 tauri-cli 가 있어야 한다.
#   DONOTE_URL=https://...  다른 서버 주소를 여는 앱을 만든다
#   DONOTE_TEST=1           트레이에 '자동 시험'이 있는 앱을 만든다
#   --install               만든 앱을 그 맥의 /Applications 에 깐다
# 둘 다 없으면 운영용이다. 설치용 dmg, 업데이트 파일(.app.tar.gz)과 서명, 버전 정보(latest-macos.json)도 만든다.
# 업데이트 서명은 열쇠를 맥에 보내지 않고 이 노트북에서 한다.
set -euo pipefail
cd "$(dirname "$0")"

install=0
for arg in "$@"; do
  case "$arg" in
    --install) install=1 ;;
    *) echo "모르는 인자예요: $arg"; exit 1 ;;
  esac
done

host=$(sed -n 's/^DONOTE_MAC_SSH=//p' .env 2>/dev/null | tail -1)
if [ -z "$host" ]; then
  echo "desktop/.env 에 DONOTE_MAC_SSH=<맥 ssh 이름> 을 적어 주세요."
  exit 1
fi

release=1
if [ -n "${DONOTE_URL:-}" ] || [ "${DONOTE_TEST:-}" = 1 ]; then
  release=0
fi
if [ "$release" = 1 ]; then
  KEY_DIR="$HOME/.config/donote-desktop"
  if [ ! -f "$KEY_DIR/updater.key" ] || [ ! -f "$KEY_DIR/updater.password" ]; then
    echo "업데이트 서명 열쇠가 없어요. ./setup-build.sh --updater 를 돌려 주세요."
    exit 1
  fi
  if ! cargo tauri --version >/dev/null 2>&1; then
    echo "tauri-cli 가 없어요. 먼저 ./setup-build.sh 를 돌려 주세요."
    exit 1
  fi
fi

url=""
if [ -n "${DONOTE_URL:-}" ]; then
  url="${DONOTE_URL%/}/"
  case "$url" in
    https://*|http://*) ;;
    *) echo "DONOTE_URL 은 http:// 나 https:// 로 시작해야 해요."; exit 1 ;;
  esac
fi

# 맥은 앱 묶음만 만들고 dmg 와 업데이트 파일은 아래에서 만든다. Tauri 의 dmg 는 Finder 를 움직여 ssh 에서 멈춘다.
# 운영용은 윈도우와 따로 버전 정보를 읽는다. 한 파일에 두면 한쪽만 올린 버전을 다른 쪽이 받으러 간다.
mkdir -p gen
python3 - "$url" "$release" > gen/macos.json <<'PY'
import json, sys
url, release = sys.argv[1], sys.argv[2] == "1"
base = json.load(open("tauri.conf.json"))
conf = {
    "bundle": {
        "createUpdaterArtifacts": False,
        "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns"],
        # 서명 인증서 없이 앱 묶음 전체에 임시 서명을 한다. 서명이 없는 묶음은 받은 뒤 손상된 앱으로 막힌다.
        "macOS": {"minimumSystemVersion": "12.0", "signingIdentity": "-"},
    },
    "plugins": {"updater": {"endpoints": []}},
}
if release:
    server = base["app"]["windows"][0]["url"].rstrip("/")
    conf["plugins"]["updater"]["endpoints"] = [f"{server}/desktop/latest-macos.json"]
if url:
    window = base["app"]["windows"][0]
    window["url"] = url
    remote = json.load(open("capabilities/remote.json"))
    remote["remote"]["urls"] = [url]
    conf["app"] = {"windows": [window], "security": {"capabilities": [remote]}}
print(json.dumps(conf, ensure_ascii=False))
PY

version=$(python3 -c 'import json; print(json.load(open("tauri.conf.json"))["version"])')
name="donote_${version}_aarch64"
if [ "${DONOTE_TEST:-}" = 1 ]; then
  name="donote_${version}_aarch64-test"
fi
features=""
if [ "${DONOTE_TEST:-}" = 1 ]; then
  features="--features autotest"
fi

REMOTE=donote-desktop-build
# 빌드 캐시(target)와 만든 아이콘은 맥에 남겨 다음 빌드를 빠르게 한다.
ssh "$host" "mkdir -p $REMOTE && cd $REMOTE && find . -mindepth 1 -maxdepth 1 ! -name target ! -name icons -exec rm -rf {} +"
tar -czf - --exclude ./target --exclude ./out --exclude ./permissions --exclude ./.env --exclude './icons/*' \
  . icons/source.svg icons/source-linux-tray.svg | ssh "$host" "tar -xzf - -C $REMOTE"

ssh "$host" bash -l -s -- "$REMOTE" "$name" "$features" <<'SH'
set -euo pipefail
source "$HOME/.cargo/env"
cd "$1"
name=$2
features=${3:-}
# 앱 아이콘은 판이 있는 기본 아이콘, 메뉴 막대는 판 없는 마크를 템플릿(모양만 쓰고 색은 OS 가 정함)으로 쓴다.
cargo tauri icon icons/source.svg -o icons >/dev/null
cargo tauri icon icons/source-linux-tray.svg -o icons/macos-tray >/dev/null
cargo tauri build --bundles app --config gen/macos.json $features
app=$(ls -d target/release/bundle/macos/*.app)
rm -rf out
mkdir -p out/dmg
# 업데이트 파일은 앱 묶음을 그대로 묶은 것이다.
COPYFILE_DISABLE=1 tar --no-xattrs -czf "out/$name.app.tar.gz" -C "$(dirname "$app")" "$(basename "$app")"
# 설치용 dmg 는 앱과 응용 프로그램 폴더 바로 가기를 담는다.
cp -R "$app" out/dmg/
ln -s /Applications out/dmg/Applications
hdiutil create -quiet -volname "두노트" -srcfolder out/dmg -fs HFS+ -format UDZO -ov "out/$name.dmg"
rm -rf out/dmg
SH

rm -rf out/macos
mkdir -p out/macos
ssh "$host" "COPYFILE_DISABLE=1 tar --no-xattrs -czf - -C $REMOTE/out ." | tar -xzf - -C out/macos

if [ "$install" = 1 ]; then
  ssh "$host" bash -s -- "$REMOTE" <<'SH'
set -euo pipefail
cd "$1"
app=$(ls -d target/release/bundle/macos/*.app)
target="/Applications/$(basename "$app")"
osascript -e 'tell application id "org.sudosoon.donote" to quit' >/dev/null 2>&1 || true
rm -rf "$target"
cp -R "$app" "$target"
echo "맥에 깔았어요: $target"
SH
fi

if [ "$release" = 1 ]; then
  key=$(cat "$HOME/.config/donote-desktop/updater.key")
  password=$(cat "$HOME/.config/donote-desktop/updater.password")
  TAURI_SIGNING_PRIVATE_KEY="$key" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$password" \
    cargo tauri signer sign "out/macos/$name.app.tar.gz" >/dev/null
  python3 - "$version" "$name" > out/macos/latest-macos.json <<'PY'
import datetime, json, sys
version, name = sys.argv[1:]
base = json.load(open("tauri.conf.json"))["app"]["windows"][0]["url"].rstrip("/")
item = {"signature": open(f"out/macos/{name}.app.tar.gz.sig").read().strip(), "url": f"{base}/desktop/{name}.app.tar.gz"}
print(json.dumps({
    "version": version,
    "notes": "",
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64-app": item, "darwin-aarch64": item},
}, indent=2))
PY
fi

echo
echo "만든 파일:"
for f in out/macos/*; do
  echo "  $(realpath "$f")"
done
