<script lang="ts">
  import { onMount } from 'svelte';
  import { duration } from '../lib/motion';
  import Settings from '../shell/Settings.svelte';
  import PageTree from '../shell/tree/PageTree.svelte';
  import { prefs, type TreeSheet } from '../stores/prefs.svelte';
  import Segmented from '../ui/Segmented.svelte';
  import Sheet from './Sheet.svelte';

  let { onclosing, onclosed }: { onclosing?: () => void; onclosed: () => void } = $props();

  const NAMES: Record<TreeSheet, string> = { tree: '페이지', settings: '설정' };
  /** 이만큼 밀면 다음 쪽으로 넘어간다(쪽 폭의 비율) */
  const TURN = 0.2;
  /** 이보다 짧게 움직이면 어느 쪽으로 미는지 아직 모른다 */
  const SLOP = 10;

  let sheet: Sheet | undefined = $state();
  let view: HTMLElement | undefined = $state();
  let then: (() => void) | null = null;
  /** 손가락을 따라가는 동안의 자리(px). 놓으면 null */
  let offset = $state<number | null>(null);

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

  // 지금 페이지가 트리 안쪽에 있어도 열면 보이게 한다. 시트가 오르기 전에 트리 칸만 굴린다. 오르는 도중에 굴리거나 시트를 감싼 칸까지 굴리면 시트가 걸려 보인다
  onMount(() => {
    if (prefs.sheet !== 'tree') return;
    const at = view?.querySelector<HTMLElement>('[aria-current="page"]');
    const pane = at?.closest<HTMLElement>('.pane');
    if (!at || !pane) return;
    const box = pane.getBoundingClientRect();
    const r = at.getBoundingClientRect();
    pane.scrollTop += r.top - box.top - (pane.clientHeight - r.height) / 2;
  });

  /** 시트 안에서 좌우로 밀어 쪽을 넘긴다. 위아래는 그 쪽을 굴리고, 트리를 끄는 동안에는 넘기지 않는다 */
  function swipe(node: HTMLElement): { destroy: () => void } {
    let start: { x: number; y: number } | null = null;
    let sideways: boolean | null = null;
    let width = 0;
    let dx = 0;

    const onstart = (e: TouchEvent): void => {
      const t = e.touches[0];
      start = e.touches.length === 1 && t && !(e.target as Element).closest('input, textarea, [contenteditable]') ? { x: t.clientX, y: t.clientY } : null;
      sideways = null;
      dx = 0;
    };
    const onmove = (e: TouchEvent): void => {
      const t = e.touches[0];
      if (!start || !t) return;
      if (node.querySelector('.tree.dragging')) {
        start = null;
        offset = null;
        return;
      }
      const x = t.clientX - start.x;
      const y = t.clientY - start.y;
      if (sideways === null) {
        if (Math.hypot(x, y) < SLOP) return;
        sideways = Math.abs(x) > Math.abs(y);
        width = node.clientWidth;
      }
      if (!sideways) return;
      if (e.cancelable) e.preventDefault();
      dx = x;
      // 끝에서는 덜 따라간다
      const base = prefs.sheet === 'settings' ? -width : 0;
      const at = base + dx;
      offset = at > 0 ? at / 3 : at < -width ? -width + (at + width) / 3 : at;
    };
    const onend = (): void => {
      if (sideways && start) {
        const to: TreeSheet = Math.abs(dx) > width * TURN ? (dx < 0 ? 'settings' : 'tree') : prefs.sheet;
        offset = null;
        prefs.setSheet(to);
      }
      start = null;
      sideways = null;
    };
    node.addEventListener('touchstart', onstart, { passive: true });
    node.addEventListener('touchmove', onmove, { passive: false });
    node.addEventListener('touchend', onend);
    node.addEventListener('touchcancel', onend);
    return {
      destroy: () => {
        node.removeEventListener('touchstart', onstart);
        node.removeEventListener('touchmove', onmove);
        node.removeEventListener('touchend', onend);
        node.removeEventListener('touchcancel', onend);
      },
    };
  }

  // 움직임의 길이가 없으면 바로 넘어간다
  const slow = duration('--t-slow') > 0;
</script>

<Sheet bind:this={sheet} title={NAMES[prefs.sheet]} fill {onclosing} onclosed={closed}>
  {#snippet head()}
    <div class="switch">
      <Segmented round label="페이지와 설정" options={[{ value: 'tree', label: NAMES.tree }, { value: 'settings', label: NAMES.settings }]} value={prefs.sheet} onchange={(v) => prefs.setSheet(v)} />
    </div>
  {/snippet}
  <div class="view" data-swipe bind:this={view} use:swipe>
    <div class="track" class:second={prefs.sheet === 'settings'} class:held={offset !== null} class:slow style:transform={offset !== null ? `translateX(${offset}px)` : undefined}>
      <div class="pane" inert={prefs.sheet !== 'tree' && offset === null}><PageTree drag {away} /></div>
      <div class="pane" inert={prefs.sheet !== 'settings' && offset === null}><Settings grouped /></div>
    </div>
  </div>
</Sheet>

<style>
  .switch { display: flex; align-items: center; min-width: 0; }
  .view { display: flex; flex: 1 1 auto; min-height: 0; overflow: hidden; touch-action: pan-y; }
  /* 두 쪽 중 긴 쪽에 높이를 맞추고 쪽마다 따로 굴러간다 */
  .track { display: grid; flex: 1; grid-template-columns: 100% 100%; grid-template-rows: minmax(0, 1fr); min-width: 0; min-height: min(50dvh, 100%); }
  .track.slow { transition: transform var(--t-slow) var(--ease); }
  .track.held { transition: none; }
  .second { transform: translateX(-100%); }
  .pane {
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 4px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
  .pane[inert] { visibility: hidden; transition: visibility 0s var(--t-slow); }
</style>
