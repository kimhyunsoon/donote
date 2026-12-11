<script lang="ts">
  import Segmented from '../ui/Segmented.svelte';
  import CopyField from './CopyField.svelte';

  // AI 에 키를 등록하는 순서. 키를 모르면 넣을 자리만 보인다
  let { secret }: { secret?: string } = $props();

  type Client = 'claude' | 'code';

  interface Step {
    text: string;
    /** 복사 칸 */
    copy?: { label: string; value: string; mono?: boolean };
    image?: string;
  }

  const address = `${location.origin}/api/mcp`;
  const key = $derived(secret ?? '<키>');

  let client = $state<Client>('claude');

  const steps = $derived.by((): Step[] => {
    if (client === 'claude') {
      return [
        { text: 'claude.ai 에서 설정의 커넥터를 열고 사용자 정의 커넥터를 추가해요.' },
        { text: '이름은 donote 로 적고, 주소에 서버 주소를 넣어요.', copy: { label: '서버 주소', value: address } },
        { text: '고급 설정에서 요청 헤더를 골라 이름에 Authorization, 값에 아래 글을 넣어요.', copy: { label: '헤더 값', value: `Bearer ${key}`, mono: true } },
        { text: '추가하면 Claude 데스크톱과 모바일 앱에도 그대로 보여요. 대화의 도구 메뉴에서 donote 를 켜고 써요.' },
      ];
    }
    return [
      { text: '터미널에서 아래 줄을 한 번 실행해요.', copy: { label: '연결 명령', value: `claude mcp add --transport http donote ${address} --header "Authorization: Bearer ${key}"`, mono: true } },
      { text: 'Claude Code 를 다시 열고 /mcp 에서 donote 가 연결됐는지 봐요.' },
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
  {#if !secret}<p class="sub small">&lt;키&gt; 자리에는 만들 때 복사한 키를 넣어요.</p>{/if}
  <ol>
    {#each steps as s, i (`${client}-${i}`)}
      <li>
        <span class="n num">{i + 1}</span>
        <div class="body">
          <p>{s.text}</p>
          {#if s.copy}<CopyField label={s.copy.label} value={s.copy.value} mono={s.copy.mono} />{/if}
          {#if s.image}<img src={s.image} alt="" loading="lazy" />{/if}
        </div>
      </li>
    {/each}
  </ol>
</div>

<style>
  .guide { display: flex; flex-direction: column; gap: 12px; }
  .small { font-size: var(--fs-small); }
  .tabs { display: flex; }
  ol { display: flex; flex-direction: column; gap: 14px; margin: 0; padding: 0; list-style: none; }
  li { display: flex; gap: 10px; }
  .n { display: grid; place-items: center; flex-shrink: 0; width: 22px; height: 22px; border-radius: 50%; background: var(--sel); color: var(--sub); font-size: var(--fs-small); }
  .body { display: flex; flex-direction: column; gap: 8px; flex: 1; min-width: 0; }
  img { width: 100%; border: 1px solid var(--line); border-radius: var(--r); }
</style>
