#!/usr/bin/env bash
# 윈도우 설치 프로그램(NSIS setup.exe)을 만들어 desktop/out/ 에 둔다.
#   DONOTE_URL=https://...  다른 서버 주소를 여는 exe 를 만든다
#   DONOTE_TEST=1           트레이에 '자동 시험'이 있는 exe 를 만든다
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

if grep -q '"updater"' tauri.conf.json; then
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
if [ -n "${DONOTE_URL:-}" ]; then
  url="${DONOTE_URL%/}/"
  case "$url" in
    https://*|http://*) ;;
    *) echo "DONOTE_URL 은 http:// 나 https:// 로 시작해야 해요."; exit 1 ;;
  esac
  # 창 주소와 원격 권한의 주소를 함께 바꾼다. 권한을 설정에 직접 넣으면 capabilities/ 의 파일은 쓰이지 않는다.
  python3 - "$url" > gen/url.json <<'PY'
import json, sys
conf = json.load(open("tauri.conf.json"))
window = conf["app"]["windows"][0]
window["url"] = sys.argv[1]
remote = json.load(open("capabilities/remote.json"))
remote["remote"]["urls"] = [sys.argv[1]]
print(json.dumps({"app": {"windows": [window], "security": {"capabilities": [remote]}}}, ensure_ascii=False))
PY
  args+=(--config gen/url.json)
fi
if [ "${DONOTE_TEST:-}" = 1 ]; then
  args+=(--features autotest)
fi

# 판 정보를 exe 에 새기는 단계가 링크 때마다 한 번만 되므로 exe 를 지워 다시 링크하게 한다.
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
if [ -f "$setup.sig" ]; then
  cp "$setup.sig" "out/$name.sig"
fi
echo
echo "만든 파일:"
for f in out/*; do
  echo "  $(realpath "$f")"
  echo "  sha256 $(sha256sum "$f" | cut -d' ' -f1)"
done
