<script lang="ts">
  import Settings from '../shell/Settings.svelte';
  import Sheet from './Sheet.svelte';

  let { onclosing, onclosed }: { onclosing?: () => void; onclosed: () => void } = $props();
</script>

<Sheet title="설정" fill {onclosing} {onclosed}>
  <div class="pane"><Settings grouped /></div>
</Sheet>

<style>
  .pane {
    flex: 1 1 auto;
    min-height: min(50dvh, 100%);
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 4px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
</style>
