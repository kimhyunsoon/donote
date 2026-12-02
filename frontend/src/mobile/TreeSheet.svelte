<script lang="ts">
  import Settings from '../shell/Settings.svelte';
  import PageTree from '../shell/tree/PageTree.svelte';
  import { prefs, type TreeSheet } from '../stores/prefs.svelte';
  import Icon from '../ui/Icon.svelte';
  import Sheet from './Sheet.svelte';

  let { onclosed }: { onclosed: () => void } = $props();

  const NAMES: Record<TreeSheet, string> = { tree: '페이지', settings: '설정' };

  let sheet: Sheet | undefined = $state();
  let then: (() => void) | null = null;

  /** 시트가 히스토리 한 칸을 쓰므로 닫힌 뒤에 옮겨 간다 */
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
</script>

<Sheet bind:this={sheet} title={NAMES[prefs.sheet]} onclosed={closed}>
  {#snippet head()}
    <div class="switch">
      <button type="button" aria-label="페이지 쪽으로" disabled={prefs.sheet === 'tree'} onclick={() => prefs.setSheet('tree')}><Icon name="caret-left" size={18} /></button>
      <h2 aria-live="polite">{NAMES[prefs.sheet]}</h2>
      <button type="button" aria-label="설정 쪽으로" disabled={prefs.sheet === 'settings'} onclick={() => prefs.setSheet('settings')}><Icon name="caret-right" size={18} /></button>
      <span class="dots" aria-hidden="true"><i class:on={prefs.sheet === 'tree'}></i><i class:on={prefs.sheet === 'settings'}></i></span>
    </div>
  {/snippet}
  <div class="view">
    <div class="track" class:second={prefs.sheet === 'settings'}>
      <div class="pane" inert={prefs.sheet !== 'tree'}><PageTree drag {away} /></div>
      <div class="pane" inert={prefs.sheet !== 'settings'}><Settings /></div>
    </div>
  </div>
</Sheet>

<style>
  .switch { display: flex; align-items: center; gap: 2px; min-width: 0; margin-left: -12px; }
  .switch button { display: grid; place-items: center; width: 40px; height: 44px; border-radius: var(--r); color: var(--ink); }
  .switch button:disabled { color: var(--sub); opacity: 0.35; }
  h2 { min-width: 4.5em; font-size: 1.07rem; text-align: center; }
  .dots { display: flex; gap: 5px; margin-left: 8px; }
  .dots i { width: 6px; height: 6px; border-radius: 50%; background: var(--line); transition: background-color var(--t) var(--ease); }
  .dots .on { background: var(--ink); }
  .view { overflow: hidden; }
  .track { display: grid; grid-template-columns: 100% 100%; min-height: 50dvh; transition: transform var(--t-slow) var(--ease); }
  .second { transform: translateX(-100%); }
  .pane { min-width: 0; padding-bottom: 8px; }
  .pane[inert] { visibility: hidden; transition: visibility 0s var(--t-slow); }
</style>
