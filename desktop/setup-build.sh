#!/usr/bin/env bash
# 윈도우 설치 프로그램을 교차 빌드할 도구를 갖춘다. 이미 있는 것은 건너뛴다.
set -euo pipefail
cd "$(dirname "$0")"

XWIN_VERSION=0.24.2
TAURI_CLI_VERSION=2.13.0
NSIS_VERSION=3.13
NSIS_ZIP_SHA256=ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8
NSIS_SRC_SHA256=a8ffe024602d46b6d766f9e1ce30c324ad2a24daeacd3efc2642d436a0c157ac
NSIS_DIR="$HOME/.cache/donote-desktop/nsis-$NSIS_VERSION"
TOOLCHAIN=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)

rustup toolchain install "$TOOLCHAIN" --profile minimal --component rustfmt,clippy
rustup target add --toolchain "$TOOLCHAIN" x86_64-pc-windows-msvc

if ! cargo xwin --version 2>/dev/null | grep -q "$XWIN_VERSION"; then
  cargo install --locked "cargo-xwin@$XWIN_VERSION"
fi
if ! cargo tauri --version 2>/dev/null | grep -q "$TAURI_CLI_VERSION"; then
  cargo install --locked "tauri-cli@$TAURI_CLI_VERSION"
fi

missing=0
for tool in clang lld-link llvm-rc scons g++; do
  if ! command -v "$tool" >/dev/null; then
    echo "$tool 이 없어요. 'sudo pacman -S clang lld llvm scons gcc zlib' 로 설치해 주세요."
    missing=1
  fi
done
if [ "$missing" = 1 ]; then
  exit 1
fi

# makensis 는 스텁과 같은 설정(32비트, 문자열 길이 1024)으로 빌드되어야 설치 프로그램이 제대로 돈다.
# 배포판 패키지는 설정이 달라 쓰지 않고, 공식 zip 의 스텁과 플러그인에 공식 소스로 빌드한 makensis 를 더한다.
if [ ! -x "$NSIS_DIR/Bin/makensis" ]; then
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  base="https://downloads.sourceforge.net/project/nsis/NSIS%203/$NSIS_VERSION"
  curl -fsSL -o "$work/nsis.zip" "$base/nsis-$NSIS_VERSION.zip"
  curl -fsSL -o "$work/src.tar.bz2" "$base/nsis-$NSIS_VERSION-src.tar.bz2"
  echo "$NSIS_ZIP_SHA256  $work/nsis.zip" | sha256sum -c --quiet
  echo "$NSIS_SRC_SHA256  $work/src.tar.bz2" | sha256sum -c --quiet
  unzip -q "$work/nsis.zip" -d "$work"
  tar xjf "$work/src.tar.bz2" -C "$work"
  (cd "$work/nsis-$NSIS_VERSION-src" && scons -Q SKIPSTUBS=all SKIPPLUGINS=all SKIPUTILS=all SKIPMISC=all \
    NSIS_CONFIG_CONST_DATA_PATH=no PREFIX="$work/compiler" install-compiler >/dev/null)
  mv "$work/compiler/makensis" "$work/nsis-$NSIS_VERSION/Bin/makensis"
  rm -rf "$NSIS_DIR"
  mkdir -p "$(dirname "$NSIS_DIR")"
  mv "$work/nsis-$NSIS_VERSION" "$NSIS_DIR"
fi
if ! "$NSIS_DIR/Bin/makensis" -HDRINFO | grep -q "NSIS_MAX_STRLEN=1024"; then
  echo "makensis 설정이 스텁과 맞지 않아요. $NSIS_DIR 를 지우고 다시 돌려 주세요."
  exit 1
fi
echo "빌드 도구가 갖춰졌어요."
