#!/usr/bin/env bash
# dogroo 저장소의 gateway/hooks.json 이 부르는 웹훅. 직접 실행해도 된다
#   FORCE=1 deploy.sh   바뀐 것이 없어도 전부 다시 빌드
#
# 서비스마다 마지막으로 배포한 커밋을 적어 두고, 그 뒤로 해당 경로가 바뀐 서비스만 빌드한다.
# 실패하면 적지 않으므로 다음 배포에서 다시 빌드한다.
set -euo pipefail

APP=donote
REPO_DIR="${REPO_DIR:-/root/workspace/$APP}"
LOG_FILE="${DEPLOY_LOG:-/var/log/$APP-deploy.log}"
STATE_DIR="${DEPLOY_STATE_DIR:-/var/lib/do-deploy/$APP}"
# 서비스 → 이미지에 영향을 주는 경로 (저장소 루트 기준)
declare -A PATHS=(
  [backend]="backend deploy/docker-compose.yml"
  [agent]="backend deploy/docker-compose.yml"
  [frontend]="frontend deploy/docker-compose.yml"
)

# 실행 중에 git reset 으로 이 파일이 바뀌어도 되게 전체를 함수로 감싼다
main() {
  # do 앱이 함께 쓰는 잠금. 서버에서 빌드가 겹치지 않게 앞선 배포를 기다린다
  exec 9>/tmp/do-series-deploy.lock
  flock 9

  echo "[$(date '+%F %T')] 배포 시작"
  cd "$REPO_DIR"
  # 서버의 git 이 1.8 이라 FETCH_HEAD 로 맞춘다
  git fetch origin main
  git reset --hard FETCH_HEAD
  local head; head=$(git rev-parse HEAD)
  mkdir -p "$STATE_DIR"

  # 방화벽 규칙을 먼저 적용한다. 실패하면 배포하지 않는다
  install -m755 deploy/firewall.sh /usr/local/sbin/donote-firewall
  /usr/local/sbin/donote-firewall

  local targets=() svc last
  for svc in backend agent frontend; do
    last=$(cat "$STATE_DIR/$svc" 2>/dev/null || true)
    if [[ "${FORCE:-0}" == 1 || -z "$last" ]] \
      || ! git cat-file -e "$last^{commit}" 2>/dev/null \
      || [[ -n "$(git diff --name-only "$last" "$head" -- ${PATHS[$svc]})" ]] \
      || [[ -z "$(cd deploy && docker compose ps -q "$svc")" ]]; then
      targets+=("$svc")
    fi
  done

  cd deploy
  if (( ${#targets[@]} )); then
    echo "빌드 대상: ${targets[*]}"
    # 캐시로만 빌드해 태그만 옮겨 간 경우에도 지금 태그의 이미지로 돌게 다시 만든다
    docker compose up -d --build --force-recreate --remove-orphans "${targets[@]}"
    for svc in "${targets[@]}"; do echo "$head" > "$STATE_DIR/$svc"; done
  else
    echo "바뀐 것이 없어 빌드하지 않음"
  fi
  # 빌드하지 않은 서비스도 떠 있게 한다
  docker compose up -d --remove-orphans

  # 태그 없는 이전 이미지를 지운다
  docker image prune -f
  echo "[$(date '+%F %T')] 배포 끝"
}

main "$@" >> "$LOG_FILE" 2>&1
