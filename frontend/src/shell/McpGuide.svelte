<script lang="ts">
  import keyShot from '../assets/mcp/claude-key.webp';
  import menuShot from '../assets/mcp/claude-menu.webp';
  import urlShot from '../assets/mcp/claude-url.webp';
  import { SETUP_ASK } from '../lib/pensieve';
  import CopyField from './CopyField.svelte';

  // 처음 쓰는 사람이 그대로 따라 하는 순서. 커넥터 하나로 Claude 앱과 Claude Code 에 함께 붙는다
  interface Step {
    text: string;
    /** 복사 칸 */
    copy?: { label: string; value: string; mono?: boolean };
    image?: string;
    /** 이미지가 넘지 않는 폭(px). 찍은 화면의 실제 크기 */
    width?: number;
  }

  const address = `${location.origin}/api/mcp`;

  const steps: Step[] = [
    { text: 'claude.ai 의 플러그인 화면에서 추가를 누르고 커스텀 커넥터 추가를 골라요.', image: menuShot, width: 300 },
    { text: '서버 URL 칸에 이 주소를 붙여 넣고 계속을 눌러요.', copy: { label: '서버 주소', value: address }, image: urlShot, width: 560 },
    { text: '이름은 donote, 로그인 방식은 API 키로 두고 만든 키를 붙여 넣은 뒤 추가를 눌러요.', image: keyShot, width: 560 },
    { text: 'Claude 에게 이 문장을 보내면 처음 설정을 도와줘요.', copy: { label: '첫 문장', value: SETUP_ASK } },
  ];
</script>

<div class="guide">
  <ol>
    {#each steps as s, i (i)}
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
  <p class="sub">Claude 앱과 Claude Code 에 함께 연결돼요. 더 필요한 것이 있으면 Claude 가 알려 줘요.</p>
</div>

<style>
  .guide { display: flex; flex-direction: column; gap: 12px; }
  ol { display: flex; flex-direction: column; gap: 14px; margin: 0; padding: 0; list-style: none; }
  li { display: flex; gap: 10px; }
  .n { display: grid; place-items: center; flex-shrink: 0; width: 22px; height: 22px; border-radius: 50%; background: var(--sel); color: var(--sub); font-size: var(--fs-small); }
  .body { display: flex; flex-direction: column; gap: 8px; flex: 1; min-width: 0; }
  img { width: 100%; border: 1px solid var(--line); border-radius: var(--r); }
</style>
