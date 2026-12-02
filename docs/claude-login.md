# 서버의 Claude 로그인

실행기는 구독 계정의 일반 로그인을 쓴다. 로그인에는 끝나는 날이 있고, 처음 할 때와 갱신할 때 절차가 같다.

## 끝나는 날 보기

서버에 root 로 SSH 접속해 실행한다. `Sign-in ends` 줄의 앞 날짜 전에 갱신한다.

```sh
docker exec donote-agent claude auth status --text < /dev/null
```

## 로그인, 갱신

1. 서버에 root 로 SSH 접속해 실행한다. `tmux` 안에서는 하지 않는다.

   ```sh
   cd /root/workspace/donote/deploy
   docker compose run --rm -it --entrypoint claude agent auth login
   ```

2. 나온 주소 전체를 브라우저에서 열어 구독 계정으로 승인하고, 나온 코드를 터미널에 붙여 넣는다.
3. 확인한다. 둘째 명령에 답이 와야 한다.

   ```sh
   docker exec donote-agent claude auth status --text < /dev/null
   docker exec donote-agent claude -p --model haiku "한 단어로 답해: 준비됐어?" < /dev/null
   ```

4. 끝나는 날을 달력에 적고 며칠 전에 알림을 둔다.

실행기를 다시 띄우지 않아도 다음 요청부터 새 로그인을 쓴다. 로그인이 끝나면 요청이 "다시 로그인이 필요해요" 로 실패하고, 앱은 설정의 Claude 연결과 토스트로 다시 로그인이 필요하다고 알린다. 요청이 로그인 문제로 실패한 뒤에는 위의 확인 명령으로는 이 표시가 사라지지 않으므로, 갱신한 뒤 앱에서 요청을 하나 보내 통과하면 사라진다.

## 주의

`/etc/donote/agent.env` 에 `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN` 을 두지 않는다. 일반 로그인보다 먼저 쓰인다.
