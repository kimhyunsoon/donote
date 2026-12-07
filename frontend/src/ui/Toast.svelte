<script lang="ts">
  import { leave } from '../lib/motion';
  import { toast } from '../stores/toast.svelte';
  import ToastBody from './ToastBody.svelte';

  let area: HTMLElement | undefined = $state();

  // 사진 뷰어와 모달은 맨 위 층에 뜬다. 토스트도 그 층에 두고, 새로 뜰 때마다 그 위로 다시 올린다
  $effect(() => {
    if (!area || !toast.current) return;
    if (area.matches(':popover-open')) area.hidePopover();
    area.showPopover();
  });

  function run(): void {
    const action = toast.current?.action;
    toast.hide();
    action?.run();
  }
</script>

<div class="area" role="status" aria-live="polite" popover="manual" bind:this={area}>
  {#if toast.current}
    {#key toast.current}
      <div class="one" out:leave|global={{ kind: 'toast' }}><ToastBody notice={toast.current} onaction={run} /></div>
    {/key}
  {/if}
</div>

<style>
  /* 아래 막대의 바닥 여백과 같은 셈으로 막대 바로 위에 둔다. 떠 있는 창과 팝업의 층(z 120)보다 위다 */
  .area { inset: auto; width: auto; height: auto; margin: 0; padding: 0; border: 0; background: none; color: inherit; overflow: visible; position: fixed; left: 16px; right: 16px; bottom: calc(84px + max(14px, env(safe-area-inset-bottom)) + var(--cards, 0px)); transition: bottom var(--t) var(--ease); z-index: 125; display: flex; flex-direction: column; align-items: center; gap: 8px; pointer-events: none; }
  .one { min-width: min(320px, 100%); max-width: 560px; pointer-events: auto; animation: toast-in var(--t-pop) var(--ease-pop); }
  /* 화면 자판이 떠 있으면 고정된 바닥이 자판 밑에 깔리므로 보이는 영역의 바닥에서 잰다. 아래 막대가 있으면 그 위, 글을 쓰는 중이면 자판 내리기 단추 위다 */
  :global(html.kb) .area { bottom: auto; top: calc(var(--vv-top, 0px) + var(--vv-height, 100dvh) - 92px - var(--cards, 0px)); transform: translateY(-100%); }
  :global(html.kb:has([data-bottom].away)) .area { top: calc(var(--vv-top, 0px) + var(--vv-height, 100dvh) - 60px); }
  /* PC 에서는 사이드 패널을 뺀 자리의 가운데, 아래 막대와 같은 줄에 둔다 */
  @media (min-width: 1024px) {
    .area { left: calc(var(--side) + 16px); }
  }
  /* 결과 카드가 아래 막대 위에 오는 PC 폭(DesktopShell 의 .float)에서는 카드 위로 띄운다. 카드가 없으면 --cards 가 0 이라 자리가 그대로다 */
  @media (min-width: 1024px) and (max-width: 1319.98px) {
    .area { bottom: calc(84px + max(14px, env(safe-area-inset-bottom)) + var(--cards, 0px) + min(var(--cards, 0px), 18px)); }
  }
</style>
