<script lang="ts">
  import { onMount } from 'svelte';
  import PensieveGroup from '../shell/pensieve/PensieveGroup.svelte';
  import PageTree from '../shell/tree/PageTree.svelte';
  import Sheet from './Sheet.svelte';

  let { onclosing, onclosed }: { onclosing?: () => void; onclosed: () => void } = $props();

  let sheet: Sheet | undefined = $state();
  let pane: HTMLElement | undefined = $state();
  let then: (() => void) | null = null;

  /** 시트가 다 내려간 뒤에 옮겨 간다 */
  function away(run: () => void): void {
    then = run;
    sheet?.close();
  }

  function closed(): void {
    onclosed();
    const run = then;
    then = null;
    run?.();
  }

  // 지금 페이지가 트리 안쪽에 있어도 열면 보이게 한다. 시트가 오르기 전에 트리 칸만 스크롤한다. 오르는 도중에 스크롤하거나 시트를 감싼 칸까지 스크롤하면 시트가 걸려 보인다
  onMount(() => {
    const at = pane?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!at || !pane) return;
    const box = pane.getBoundingClientRect();
    const r = at.getBoundingClientRect();
    pane.scrollTop += r.top - box.top - (pane.clientHeight - r.height) / 2;
  });
</script>

<Sheet bind:this={sheet} title="페이지" fill {onclosing} onclosed={closed}>
  <div class="pane" bind:this={pane}><PageTree drag {away} /><div class="mind"><PensieveGroup {away} /></div></div>
</Sheet>

<style>
  .mind { margin: 16px -8px 0; }
  .pane {
    flex: 1 1 auto;
    min-height: min(50dvh, 100%);
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 4px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
</style>
