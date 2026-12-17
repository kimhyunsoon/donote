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
      { text: 'claude.ai 에 커넥터를 추가했다면 Claude Code 에도 자동으로 붙어요. 이 순서는 건너뛰어도 돼요.' },
      { text: '커넥터 없이 Claude Code 에만 붙이려면 터미널에서 아래 명령을 실행해요.', copy: { label: '연결 명령', value: `claude mcp add --transport http donote ${address} --header "Authorization: Bearer ${secret ?? '<키>'}"`, mono: true } },
      { text: '명령이 실패할 때 맞는 기억을 알려 주는 기능은 기기마다 깔아요. Claude Code 의 /plugin 에서 아래 마켓을 더하고 pensieve-hooks 를 깔아요. Claude Code 가 먼저 권하기도 해요.', copy: { label: '마켓', value: 'kimhyunsoon/donote', mono: true } },
      { text: '깔 때 묻는 키 칸에는 Pensieve 를 떠올리기만으로 골라 만든 키를 넣어요. 윈도우는 Git for Windows 가 있어야 동작해요.' },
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
