#!/usr/bin/env bash
# 실행기 네트워크(br-donote)에서 사설 대역과 이 서버로 가는 새 연결을 막는다. 여러 번 실행해도 같다.
# 응답 패킷과 backend 에서 실행기(4448)로 가는 연결, 공인 주소는 지나간다.
set -euo pipefail

BRIDGE=br-donote
OUT=DONOTE-AGENT
IN=DONOTE-AGENT-IN

# 같은 브리지 안의 통신(실행기에서 backend)도 규칙을 지나게 한다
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

# docker 는 DOCKER-USER 가 이미 있으면 내용을 그대로 둔다. 그래서 docker 보다 먼저 만들어도 된다
iptables -n -L DOCKER-USER >/dev/null 2>&1 || iptables -N DOCKER-USER
iptables -C DOCKER-USER -i $BRIDGE -j $OUT 2>/dev/null || iptables -I DOCKER-USER 1 -i $BRIDGE -j $OUT
# firewalld 를 다시 읽으면 docker 가 브리지마다 ACCEPT 를 DOCKER-USER 위에 둔다. 그래서 FORWARD 맨 앞에도 건다.
# 앞에 먼저 넣고 밀려난 것을 지워 막히지 않는 틈이 없게 한다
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
