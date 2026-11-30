#!/usr/bin/env bash
# 실행기 네트워크(br-donote)의 방화벽 규칙. 여러 번 실행해도 같다
set -euo pipefail

BRIDGE=br-donote
OUT=DONOTE-AGENT
IN=DONOTE-AGENT-IN

# 브리지 안의 통신에도 iptables 를 쓴다
modprobe br_netfilter 2>/dev/null || true
[[ "$(cat /proc/sys/net/bridge/bridge-nf-call-iptables)" == 1 ]] \
  || echo 1 > /proc/sys/net/bridge/bridge-nf-call-iptables

# 두 체인의 내용을 한 번에 바꾼다
iptables-restore --noflush <<RULES
*filter
:$OUT - [0:0]
:$IN - [0:0]
-A $OUT -m conntrack --ctstate ESTABLISHED,RELATED -j RETURN
-A $OUT -o $BRIDGE -p tcp -m tcp --dport 4448 -j RETURN
-A $OUT -o $BRIDGE -j DROP
-A $OUT -d 0.0.0.0/8 -j DROP
-A $OUT -d 10.0.0.0/8 -j DROP
-A $OUT -d 100.64.0.0/10 -j DROP
-A $OUT -d 127.0.0.0/8 -j DROP
-A $OUT -d 169.254.0.0/16 -j DROP
-A $OUT -d 172.16.0.0/12 -j DROP
-A $OUT -d 192.168.0.0/16 -j DROP
-A $OUT -d 224.0.0.0/3 -j DROP
-A $IN -m conntrack --ctstate ESTABLISHED,RELATED -j RETURN
-A $IN -j DROP
COMMIT
RULES

# docker 보다 먼저 만들어도 된다
iptables -n -L DOCKER-USER >/dev/null 2>&1 || iptables -N DOCKER-USER
iptables -C DOCKER-USER -i $BRIDGE -j $OUT 2>/dev/null || iptables -I DOCKER-USER 1 -i $BRIDGE -j $OUT
# FORWARD 맨 앞에 한 줄만 둔다
HOOK="-A FORWARD -i $BRIDGE -j $OUT"
if [[ "$(iptables -S FORWARD | sed -n 2p)" != "$HOOK" ]]; then
  iptables -I FORWARD 1 -i $BRIDGE -j $OUT
fi
while (( $(iptables -S FORWARD | grep -cxF -- "$HOOK") > 1 )); do
  # 첫 줄은 기본 정책(-P)이라 규칙 번호는 줄 번호보다 하나 작다
  line=$(iptables -S FORWARD | grep -nxF -- "$HOOK" | tail -n 1 | cut -d: -f1)
  iptables -D FORWARD $(( line - 1 ))
done
iptables -C INPUT -i $BRIDGE -j $IN 2>/dev/null || iptables -I INPUT 1 -i $BRIDGE -j $IN
