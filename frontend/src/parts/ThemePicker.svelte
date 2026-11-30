<script lang="ts">
  import { applyTheme, currentTheme, type ThemeMode } from '../lib/theme';

  const MODES: { mode: ThemeMode; label: string }[] = [
    { mode: 'auto', label: '자동' },
    { mode: 'light', label: '라이트' },
    { mode: 'dark', label: '다크' },
  ];
  let mode = $state(currentTheme());

  function pick(m: ThemeMode): void {
    mode = m;
    applyTheme(m);
  }
</script>

<div class="seg" role="group" aria-label="테마">
  {#each MODES as m (m.mode)}
    <button class:on={mode === m.mode} aria-pressed={mode === m.mode} onclick={() => pick(m.mode)}>{m.label}</button>
  {/each}
</div>

<style>
  .seg { display: flex; gap: 2px; padding: 3px; border-radius: 10px; background: var(--hover); }
  button { min-height: 44px; padding: 0 16px; border-radius: 8px; color: var(--text-sub); font-weight: 600; }
  .on { background: var(--bg); color: var(--text); box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12); }
</style>
