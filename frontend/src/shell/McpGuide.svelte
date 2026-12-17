<script lang="ts">
  import keyShot from '../assets/mcp/claude-key.webp';
  import menuShot from '../assets/mcp/claude-menu.webp';
  import urlShot from '../assets/mcp/claude-url.webp';
  import Segmented from '../ui/Segmented.svelte';
  import { SETUP_ASK } from '../lib/pensieve';
  import CopyField from './CopyField.svelte';

  // AI 에 키를 등록하는 순서. 키를 모르면 넣을 자리만 보인다
  let { secret }: { secret?: string } = $props();

  type Client = 'claude' | 'code';

  interface Step {
    text: string;
    /** 복사 칸 */
    copy?: { label: string; value: string; mono?: boolean };
    image?: string;
    /** 이미지가 넘지 않는 폭(px). 찍은 화면의 실제 크기 */
    width?: number;
  }

  const address = `${location.origin}/api/mcp`;
  /** Pensieve 처음 설정을 AI 에게 부탁하는 첫 문장 */
  const firstAsk: Step = { text: 'Pensieve 를 처음 쓰면 AI 에게 이 문장을 말해 기본 설정을 받아요.', copy: { label: '첫 문장', value: SETUP_ASK } };

  let client = $state<Client>('claude');

  const steps = $derived.by((): Step[] => {
    if (client === 'claude') {
      return [
        { text: 'claude.ai 의 플러그인 화면에서 추가 > 커스텀 커넥터 추가.', image: menuShot, width: 300 },
        { text: '서버 URL 에 아래 주소를 넣고 계속.', copy: { label: '서버 주소', value: address }, image: urlShot, width: 560 },
        { text: '이름은 donote, 로그인 방식은 API 키. API 키 칸에 만든 키를 붙여 넣고 추가. 전송 방식은 Authorization: Bearer 그대로.', image: keyShot, width: 560 },
        { text: '추가한 커넥터는 Claude 데스크톱과 모바일 앱에도 그대로 보임. 키를 바꿀 때는 커넥터를 제거하고 다시 추가.' },
        firstAsk,
      ];
    }
    return [
      { text: '터미널에서 아래 명령을 실행해 donote 플러그인을 깔아요. 도구와 함께, 명령이 실패하면 맞는 기억을 AI 에게 알려 주는 기능도 들어와요.', copy: { label: '설치 명령', value: 'claude plugin marketplace add kimhyunsoon/donote && claude plugin install donote@donote', mono: true } },
      { text: 'Claude Code 에서 아래 명령을 치고 주소와 키를 넣어요.', copy: { label: '설정 명령', value: '/plugin configure donote@donote', mono: true } },
      { text: '주소 칸에는 이 주소를 넣어요.', copy: { label: 'donote 주소', value: location.origin } },
      secret ? { text: '키 칸에는 이 키를 붙여 넣어요.', copy: { label: '키', value: secret, mono: true } } : { text: '키 칸에는 만들 때 복사한 키를 붙여 넣어요.' },
      { text: 'claude.ai 에 donote 커넥터를 이미 추가했다면 Claude Code 의 /mcp 에서 claude.ai donote 를 꺼요. 도구가 두 벌 생기지 않고, claude.ai 채팅에서는 그대로 쓸 수 있어요.' },
      { text: 'Claude Code 를 다시 열고 /mcp 에서 donote 연결을 확인해요. 윈도우는 Git for Windows 가 있어야 기억 알림이 동작해요.' },
      firstAsk,
    ];
  });
</script>

<div class="guide">
  <div class="tabs"><Segmented
    label="AI"
    options={[
      { value: 'claude', label: 'claude.ai' },
      { value: 'code', label: 'Claude Code' },
    ]}
    value={client}
    onchange={(v) => (client = v)}
  /></div>
  <ol>
    {#each steps as s, i (`${client}-${i}`)}
      <li>
        <span class="n num">{i + 1}</span>
        <div class="body">
          <p>{s.text}</p>
          {#if s.copy}<CopyField label={s.copy.label} value={s.copy.value} mono={s.copy.mono} />{/if}
          {#if s.image}<img src={s.image} alt="" loading="lazy" style:max-width="{s.width ?? 560}px" />{/if}
        </div>
      </li>
    {/each}
  </ol>
</div>

<style>
  .guide { display: flex; flex-direction: column; gap: 12px; }
  .tabs { display: flex; }
  ol { display: flex; flex-direction: column; gap: 14px; margin: 0; padding: 0; list-style: none; }
  li { display: flex; gap: 10px; }
  .n { display: grid; place-items: center; flex-shrink: 0; width: 22px; height: 22px; border-radius: 50%; background: var(--sel); color: var(--sub); font-size: var(--fs-small); }
  .body { display: flex; flex-direction: column; gap: 8px; flex: 1; min-width: 0; }
  img { width: 100%; border: 1px solid var(--line); border-radius: var(--r); }
</style>
