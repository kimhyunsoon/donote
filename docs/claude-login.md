# 서버의 Claude 로그인

서버의 실행기는 1년짜리 구독 토큰을 쓴다. 처음 넣을 때와 1년마다 바꿀 때 절차가 같다. 일반 로그인(`auth login`)은 계속 써도 늘어나지 않아 만료될 때마다 다시 해야 한다.

## 토큰 넣기, 1년마다 바꾸기

처리 중인 요청이 없을 때 한다. 실행기를 다시 띄우면 처리 중인 요청은 실패로 끝난다.

1. 브라우저가 있는 컴퓨터에서 토큰을 만든다. 구독하는 계정으로 승인한다. 토큰은 화면에 한 번 나오고 어디에도 저장되지 않는다.

   ```sh
   claude setup-token
   ```

2. 서버에 root 로 SSH 접속해 아래를 실행하고, 물으면 토큰을 붙여 넣는다. 토큰은 화면과 명령 기록에 남지 않고, 전에 넣은 토큰만 바뀐다.

   ```sh
   (
     set -euo pipefail; umask 077
     f=/etc/donote/agent.env
     read -rsp '토큰: ' t; echo
     [[ "$t" =~ ^sk-ant-oat[A-Za-z0-9_-]+$ ]] || { echo '토큰이 아니거나 잘렸습니다'; exit 1; }
     { grep -v '^CLAUDE_CODE_OAUTH_TOKEN=' "$f"; printf 'CLAUDE_CODE_OAUTH_TOKEN=%s\n' "$t"; } > "$f.new"
     mv "$f.new" "$f"
     echo "넣었습니다 (${#t}자)"
   )
   ```

   화면 폭 때문에 줄이 나뉜 토큰은 한 줄로 이어서 붙여 넣는다.

3. 실행기를 다시 띄운다. `restart` 로는 새 값이 들어가지 않는다.

   ```sh
   cd /root/workspace/donote/deploy
   docker compose up -d --force-recreate --no-deps agent
   ```

4. 확인한다. 첫 명령에 `"authMethod": "oauth_token"` 이 나오고, 둘째 명령에 답이 와야 한다. 첫 명령은 토큰이 맞는지 검사하지 않으므로 둘째까지 해야 한다.

   ```sh
   docker exec donote-agent claude auth status
   docker exec donote-agent claude -p --model haiku "한 단어로 답해: 준비됐어?" < /dev/null
   ```

   앱에서도 요청을 하나 보내 본다.

5. 만든 날과 만료일(1년 뒤)을 달력에 적고, 만료 2주 전에 알림을 둔다. 서버에서 만료일을 볼 수 없고, 앱 설정의 연결 상태는 토큰이 만료돼도 연결된 것으로 보일 수 있다. 만료되면 요청이 "다시 로그인이 필요해요" 로 실패한다.

## 안 될 때

`401` 이 나오면 토큰이 잘렸거나 만료된 것이다. 1번부터 다시 한다. 그래도 안 되면 토큰을 빼고 일반 로그인을 쓴다. 토큰이 들어 있으면 저장된 로그인보다 먼저 쓰인다.

```sh
sed -i '/^CLAUDE_CODE_OAUTH_TOKEN=/d' /etc/donote/agent.env
cd /root/workspace/donote/deploy
docker compose run --rm -it --entrypoint claude agent auth login   # 나온 주소를 브라우저에서 열고 코드를 붙여 넣는다
docker compose up -d --force-recreate --no-deps agent
```

## 주의

- `/etc/donote/agent.env` 에 `ANTHROPIC_API_KEY` 와 `ANTHROPIC_AUTH_TOKEN` 을 두지 않는다. 구독보다 먼저 쓰인다.
- 토큰을 메신저, 문서, git 에 남기지 않는다. 유출되면 계정에서 해당 승인을 취소하고 새로 만든다.
