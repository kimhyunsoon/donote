#!/usr/bin/env bash
# 윈도우 설치 프로그램(NSIS setup.exe)을 만들어 desktop/out/ 에 둔다.
#   DONOTE_URL=https://...  다른 서버 주소를 여는 exe 를 만든다
#   DONOTE_TEST=1           트레이에 '자동 시험'이 있는 exe 를 만든다
# 둘 다 없으면 운영용이다. 업데이트 서명(.sig)과 버전 정보(latest.json)도 만들어 release.sh 로 올릴 수 있다.
# 둘 가운데 하나라도 있으면 새 버전을 받지 않고 올리지도 않는다.
set -euo pipefail
cd "$(dirname "$0")"

TARGET=x86_64-pc-windows-msvc
NSIS_VERSION=$(sed -n 's/^NSIS_VERSION=//p' setup-build.sh)
export PATH="$HOME/.cache/donote-desktop/nsis-$NSIS_VERSION/Bin:$PATH"
missing=0
cargo xwin --version >/dev/null 2>&1 || missing=1
cargo tauri --version >/dev/null 2>&1 || missing=1
makensis -HDRINFO 2>/dev/null | grep -q "NSIS_MAX_STRLEN=1024" || missing=1
rustup target list --installed | grep -q "^$TARGET\$" || missing=1
if [ "$missing" = 1 ]; then
  echo "빌드 도구가 모자라요. 먼저 ./setup-build.sh 를 돌려 주세요."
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
  TAURI_SIGNING_PRIVATE_KEY=$(cat "$KEY_DIR/updater.key")
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$(cat "$KEY_DIR/updater.password")
  export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD
fi

cargo tauri icon icons/source.svg -o icons >/dev/null

mkdir -p gen
args=(--runner cargo-xwin --target "$TARGET" --bundles nsis)
url=""
if [ -n "${DONOTE_URL:-}" ]; then
  url="${DONOTE_URL%/}/"
  case "$url" in
    https://*|http://*) ;;
    *) echo "DONOTE_URL 은 http:// 나 https:// 로 시작해야 해요."; exit 1 ;;
  esac
fi
if [ "$release" = 0 ]; then
  # 업데이트 주소를 비워 새 버전을 받지 않게 한다. 주소를 바꾸면 창 주소와 원격 권한의 주소도 함께 바꾼다.
  # 권한을 설정에 직접 넣으면 capabilities/ 의 파일은 쓰이지 않는다.
  python3 - "$url" > gen/conf.json <<'PY'
import json, sys
conf = {"bundle": {"createUpdaterArtifacts": False}, "plugins": {"updater": {"endpoints": []}}}
if sys.argv[1]:
    window = json.load(open("tauri.conf.json"))["app"]["windows"][0]
    window["url"] = sys.argv[1]
    remote = json.load(open("capabilities/remote.json"))
    remote["remote"]["urls"] = [sys.argv[1]]
    conf["app"] = {"windows": [window], "security": {"capabilities": [remote]}}
print(json.dumps(conf, ensure_ascii=False))
PY
  args+=(--config gen/conf.json)
fi
if [ "${DONOTE_TEST:-}" = 1 ]; then
  args+=(--features autotest)
fi

# 버전 정보를 exe 에 새기는 단계가 링크 때마다 한 번만 되므로 exe 를 지워 다시 링크하게 한다.
rm -f "target/$TARGET/release/donote.exe" "target/$TARGET/release/deps/"donote-*.exe
cargo tauri build "${args[@]}"

version=$(python3 -c 'import json; print(json.load(open("tauri.conf.json"))["version"])')
bundle="target/$TARGET/release/bundle/nsis"
setup=$(ls "$bundle"/*_"$version"_x64-setup.exe)
rm -rf out
mkdir -p out
name="donote_${version}_x64-setup.exe"
if [ "${DONOTE_TEST:-}" = 1 ]; then
  name="donote_${version}_x64-test-setup.exe"
fi
cp "$setup" "out/$name"
if [ "$release" = 1 ]; then
  cp "$setup.sig" "out/$name.sig"
  # 깔린 앱이 읽는 버전 정보. 설치 종류를 붙인 이름을 먼저 찾으므로 같은 것을 두 이름에 둔다.
  python3 - "$version" "$name" "out/$name.sig" > out/latest.json <<'PY'
import datetime, json, sys
version, name, sig = sys.argv[1:]
base = json.load(open("tauri.conf.json"))["app"]["windows"][0]["url"].rstrip("/")
item = {"signature": open(sig).read().strip(), "url": f"{base}/desktop/{name}"}
print(json.dumps({
    "version": version,
    "notes": "",
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"windows-x86_64-nsis": item, "windows-x86_64": item},
}, indent=2))
PY
fi
echo
echo "만든 파일:"
for f in out/*; do
  echo "  $(realpath "$f")"
  echo "  sha256 $(sha256sum "$f" | cut -d' ' -f1)"
done
