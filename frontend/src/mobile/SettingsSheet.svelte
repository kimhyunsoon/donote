<script lang="ts">
  import Settings from '../shell/Settings.svelte';
  import Segmented from '../ui/Segmented.svelte';
  import { SETTINGS_PARTS, type SettingsPart } from '../ui/SettingsView.svelte';
  import Sheet from './Sheet.svelte';

  /** 처음 보일 쪽 */
  let { onclosing, onclosed, start = 'general' }: { onclosing?: () => void; onclosed: () => void; start?: SettingsPart } = $props();

  type Part = SettingsPart | 'files';

  // 연 뒤에 바뀌는 쪽은 이 창의 것이다
  // svelte-ignore state_referenced_locally
  let part = $state<Part>(start);
  let pane: HTMLElement | undefined = $state();

  function pick(next: Part): void {
    part = next;
    if (pane) pane.scrollTop = 0;
  }
</script>

<Sheet title="설정" fill {onclosing} {onclosed}>
  {#snippet head()}
    <Segmented round label="설정" options={SETTINGS_PARTS.map((p) => ({ value: p.id, label: p.label, icon: p.icon }))} value={part} onchange={pick} />
  {/snippet}
  <div class="pane" bind:this={pane}>
    {#key part}<Settings only={part} grouped />{/key}
  </div>
</Sheet>

<style>
  .pane {
    flex: 1 1 auto;
    /* 탭을 바꿔도 시트 높이가 튀지 않게 한다 */
    min-height: 62dvh;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 4px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
</style>
