#!/usr/bin/env bash
# 리눅스 앱을 빌드해 ~/.local 에 깐다. 새 버전을 받지 않으므로 껍데기를 고치면 다시 돌린다.
#   DONOTE_URL=https://...  다른 서버 주소를 여는 앱을 만든다
#   DONOTE_TEST=1           트레이에 '자동 시험'이 있는 앱을 만들고, 깔지 않고 out/linux/ 에만 둔다
#   --uninstall             깐 파일을 지운다. 로그인 같은 앱 데이터는 남긴다
set -euo pipefail
cd "$(dirname "$0")"

# Wayland 의 창 이름(app_id)이 실행 파일 이름이라 .desktop 과 아이콘도 같은 이름을 쓴다.
ID=donote
BIN="$HOME/.local/bin/donote"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor"

refresh() {
  if command -v update-desktop-database >/dev/null; then update-desktop-database -q "$APPS" || true; fi
  if command -v gtk-update-icon-cache >/dev/null; then gtk-update-icon-cache -q -t "$ICONS" || true; fi
}

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$BIN" "$APPS/$ID.desktop"
  rm -f "$ICONS"/*/apps/"$ID".png "$ICONS"/*/apps/"$ID"-notify.png
  refresh
  echo "지웠어요. 앱 데이터는 ~/.local/share/org.sudosoon.donote 에 남아 있어요."
  exit 0
fi
if [ -n "${1:-}" ]; then
  echo "모르는 인자예요: $1"
  exit 1
fi

missing=()
for pkg in webkit2gtk-4.1 libayatana-appindicator librsvg; do
  pacman -Q "$pkg" >/dev/null 2>&1 || missing+=("$pkg")
done
if [ "${#missing[@]}" -gt 0 ]; then
  echo "빌드에 필요한 패키지가 없어요. 'sudo pacman -S ${missing[*]}' 로 설치해 주세요."
  exit 1
fi
if ! cargo tauri --version >/dev/null 2>&1; then
  echo "tauri-cli 가 없어요. 먼저 ./setup-build.sh 를 돌려 주세요."
  exit 1
fi

# 리눅스는 판 없는 흰 마크를 쓴다. 트레이와 실행기가 어두운 것을 전제로 한다.
# 실행기는 icons/source-linux.svg, 앱에 넣어 트레이에 쓰는 것은 마크가 더 큰 icons/source-linux-tray.svg
# 알림은 바탕이 밝을 수 있어 흰 판이 있는 기본 아이콘 icons/source.svg 를 쓴다.
cargo tauri icon icons/source-linux.svg -o icons/linux >/dev/null
cargo tauri icon icons/source-linux-tray.svg -o icons/linux-tray >/dev/null
cargo tauri icon icons/source.svg -o icons/linux-notify >/dev/null

# 리눅스는 앱 이름을 donote 로 하고 새 버전을 받지 않는다. 주소를 바꾸면 창 주소와 원격 권한의 주소도 함께 바꾼다.
# 권한을 설정에 직접 넣으면 capabilities/ 의 파일은 쓰이지 않는다.
url=""
if [ -n "${DONOTE_URL:-}" ]; then
  url="${DONOTE_URL%/}/"
  case "$url" in
    https://*|http://*) ;;
    *) echo "DONOTE_URL 은 http:// 나 https:// 로 시작해야 해요."; exit 1 ;;
  esac
fi
mkdir -p gen
python3 - "$url" > gen/linux.json <<'PY'
import json, sys
conf = {"productName": "donote", "bundle": {"createUpdaterArtifacts": False, "icon": ["icons/linux-tray/32x32.png", "icons/linux-tray/128x128.png", "icons/linux-tray/128x128@2x.png"]}, "plugins": {"updater": {"endpoints": []}}}
if sys.argv[1]:
    window = json.load(open("tauri.conf.json"))["app"]["windows"][0]
    window["url"] = sys.argv[1]
    remote = json.load(open("capabilities/remote.json"))
    remote["remote"]["urls"] = [sys.argv[1]]
    conf["app"] = {"windows": [window], "security": {"capabilities": [remote]}}
print(json.dumps(conf, ensure_ascii=False))
PY
args=(--no-bundle --config gen/linux.json)
if [ "${DONOTE_TEST:-}" = 1 ]; then
  args+=(--features autotest)
fi
cargo tauri build "${args[@]}"

built=target/release/donote
if [ "${DONOTE_TEST:-}" = 1 ]; then
  rm -rf out/linux
  mkdir -p out/linux
  cp "$built" out/linux/donote
  echo
  echo "시험 앱: $(realpath out/linux/donote)"
  exit 0
fi

if pgrep -x donote >/dev/null; then
  echo "donote 가 켜져 있어요. 트레이에서 종료한 뒤 다시 켜야 새 앱이 돌아요."
fi
mkdir -p "$(dirname "$BIN")" "$APPS"
install -m 755 "$built" "$BIN.new"
mv -f "$BIN.new" "$BIN"
for size in 32 128 256; do
  name="${size}x${size}.png"
  if [ "$size" = 256 ]; then name="128x128@2x.png"; fi
  install -Dm 644 "icons/linux/$name" "$ICONS/${size}x${size}/apps/$ID.png"
  install -Dm 644 "icons/linux-notify/$name" "$ICONS/${size}x${size}/apps/$ID-notify.png"
done
sed -e "s|@BIN@|$BIN|g" -e "s|@ID@|$ID|g" linux/donote.desktop > "$APPS/$ID.desktop"
refresh
echo
echo "깔았어요: $BIN"
