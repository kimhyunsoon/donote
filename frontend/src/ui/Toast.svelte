<script lang="ts">
  import { leave } from '../lib/motion';
  import { claude } from '../stores/claude.svelte';
  import { toast } from '../stores/toast.svelte';
  import Button from './Button.svelte';
  import ToastBody from './ToastBody.svelte';

  function run(): void {
    const action = toast.current?.action;
    toast.hide();
    action?.run();
  }
</script>

<!-- 잠깐 뜨는 것은 위에, 닫을 때까지 남는 것은 아래에 쌓는다 -->
<div class="area" role="status" aria-live="polite">
  {#if toast.current}
    {#key toast.current}
      <div class="one" out:leave|global={{ by: 10 }}><ToastBody notice={toast.current} onaction={run} /></div>
    {/key}
  {/if}
  <!-- 닫을 때까지 남는 것은 창이 덮는 동안 숨겼다가 창이 닫히면 다시 보인다 -->
  {#if claude.warning && !toast.covered}
    {#key claude.warning}
      <div class="one" out:leave|global={{ by: 10 }}>
        <div class="pop stay">
          <span class="grow">{claude.warning}</span>
          <Button variant="ghost" small icon="x" aria-label="닫기" onclick={() => claude.close()} />
        </div>
      </div>
    {/key}
  {/if}
</div>

<style>
  .area { position: fixed; left: 16px; right: 16px; bottom: calc(98px + env(safe-area-inset-bottom) + var(--cards, 0px)); transition: bottom var(--t) var(--ease); z-index: 80; display: flex; flex-direction: column; align-items: center; gap: 8px; pointer-events: none; }
  .one { min-width: min(320px, 100%); max-width: 560px; pointer-events: auto; animation: rise var(--t) var(--ease); }
  .stay { display: flex; align-items: center; gap: 10px; min-height: 60px; padding: 9px 10px 9px 18px; }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
  /* 결과 카드가 아래 막대 위에 오는 PC 폭(DesktopShell 의 .float)에서는 카드 위로 띄운다. 카드가 없으면 --cards 가 0 이라 자리가 그대로다 */
  @media (min-width: 1024px) and (max-width: 1319.98px) {
    .area { bottom: calc(98px + env(safe-area-inset-bottom) + var(--cards, 0px) + min(var(--cards, 0px), 18px)); }
  }
</style>
