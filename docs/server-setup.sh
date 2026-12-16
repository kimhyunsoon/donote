#!/usr/bin/env bash
# donote 서버 셋업 (root 로 실행). 여러 번 실행해도 된다
#   bash server-setup.sh
#
# 먼저 되어 있어야 하는 것
#   - dogroo gateway 운영 중 (docker, 네트워크 gateway, /etc/gateway/*, webhook)
#   - dogroo main 에 donote 용 gateway 변경(Caddyfile, hooks.json, cf-ddns.sh)이 push 됨
#   - GitHub 에 donote 와 빈 donote-docs 저장소가 있고, 서버의 열쇠로 donote 를 클론할 수 있음
set -euo pipefail

REPO_SSH="git@github.com:kimhyunsoon/donote.git"
DOCS_SSH="git@github.com:kimhyunsoon/donote-docs.git"
DOGROO_DIR="/root/workspace/dogroo"
GATEWAY_DIR="$DOGROO_DIR/gateway"
DIR="/root/workspace/donote"
DATA_DIR="/root/workspace/donote-data"
BACKUP_DIR="/etc/donote/backup"
DOMAIN="donote.sudosoon.org"
# https://docs.github.com/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints
GITHUB_HOST_KEY="github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl"

step() { printf '\n\033[1;32m==> %s\033[0m\n' "$1"; }
secret() { head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n'; }

main() {

[[ $EUID -eq 0 ]] || { echo "root 로 실행하세요"; exit 1; }
docker network inspect gateway >/dev/null 2>&1 \
  || { echo "gateway 네트워크가 없습니다. dogroo gateway/README.md 의 새 서버에 설치를 먼저 하세요"; exit 1; }

step "1/6 저장소"
( cd "$DOGROO_DIR" && git fetch origin main && git reset --hard FETCH_HEAD )
grep -q 'donote-backend' "$GATEWAY_DIR/caddy/Caddyfile" \
  || { echo "    dogroo main 에 donote gateway 변경이 없습니다. dogroo 를 먼저 push 하세요"; exit 1; }
if [[ -d "$DIR/.git" ]]; then
  ( cd "$DIR" && git fetch origin main && git reset --hard FETCH_HEAD )
else
  git clone "$REPO_SSH" "$DIR"
fi

step "2/6 폴더"
install -d -m700 -o root -g root "$DATA_DIR"
install -d -m700 -o root -g root /etc/donote "$BACKUP_DIR"

step "3/6 비밀값"
if ! grep -qs '^DONOTE_DOMAIN=' /etc/gateway/caddy.env; then
  printf 'DONOTE_DOMAIN=%s\n' "$DOMAIN" >> /etc/gateway/caddy.env
fi
if ! grep -qs '^DEPLOY_KEY_DONOTE=' /etc/gateway/deploy.env; then
  printf 'DEPLOY_KEY_DONOTE=%s\n' "$(secret)" >> /etc/gateway/deploy.env
fi
if [[ ! -f /etc/donote/backend.env ]]; then
  local app_user app_pass
  read -rp "    donote 로그인 아이디: " app_user
  read -rsp "    donote 로그인 비밀번호: " app_pass; echo
  ( umask 077
    printf 'INITIAL_USERNAME=%s\nINITIAL_PASSWORD=%s\nBACKUP_URL=%s\n' \
      "$app_user" "$app_pass" "$DOCS_SSH" > /etc/donote/backend.env )
fi
if [[ ! -f "$BACKUP_DIR/id_ed25519" ]]; then
  ssh-keygen -q -t ed25519 -N '' -C donote-backup -f "$BACKUP_DIR/id_ed25519"
fi
printf '%s\n' "$GITHUB_HOST_KEY" > "$BACKUP_DIR/known_hosts"
chmod 600 /etc/donote/*.env "$BACKUP_DIR/id_ed25519"

step "4/6 DNS"
bash "$GATEWAY_DIR/cf-ddns.sh"

step "5/6 빌드와 기동 (첫 빌드는 몇 분 걸립니다)"
( exec 9>/tmp/do-series-deploy.lock; flock 9; cd "$DIR/deploy" && docker compose up -d --build )

step "6/6 게이트웨이와 웹훅"
docker exec -i gateway-caddy caddy adapt --config - --adapter caddyfile --validate < "$GATEWAY_DIR/caddy/Caddyfile" >/dev/null
# git 이 파일을 새로 만들어 바꾸면 컨테이너에는 옛 Caddyfile 이 붙어 있다. 그때만 다시 띄운다(몇 초 끊긴다)
if docker exec gateway-caddy grep -q donote-backend /etc/caddy/Caddyfile; then
  docker exec gateway-caddy caddy reload --config /etc/caddy/Caddyfile
else
  docker restart gateway-caddy
fi
# 다른 앱이 배포하는 중이면 끝난 뒤에 다시 띄운다
( exec 9>/tmp/do-series-deploy.lock; flock 9; systemctl restart webhook )
systemctl is-active webhook >/dev/null && echo "    webhook 실행 중"

printf '\n\033[1;32m끝났습니다.\033[0m\n'
echo "GitHub donote-docs 의 Deploy key (쓰기 허용):"
cat "$BACKUP_DIR/id_ed25519.pub"
}

main "$@"
