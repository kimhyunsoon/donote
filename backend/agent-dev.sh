#!/usr/bin/env bash
# 실행기 로컬 실행 (Rust, :4448). 이 컴퓨터의 claude 와 그 로그인(구독)을 쓴다
#   bash backend/agent-dev.sh
set -euo pipefail
cd "$(dirname "$0")"
set -a; source .env; set +a
[[ -n "${AGENT_TOKEN:-}" ]] || { echo "[agent] backend/.env 에 AGENT_TOKEN 을 적어 주세요." >&2; exit 1; }
# API 키가 있으면 구독보다 먼저 쓰인다
unset ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN
export WORK_DIR="${WORK_DIR:-$PWD/data/work}" RULES_FILE="$PWD/agent/rules.md"
# backend 와 실행기가 쓰는 포트를 섞지 않는다
unset PORT
exec cargo run --bin donote-agent
