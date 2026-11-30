<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    label: string;
    button: Snippet;
    children: Snippet;
  }
  let { label, button, children }: Props = $props();

  let open = $state(false);
  let root: HTMLElement | undefined = $state();

  function outside(e: PointerEvent): void {
    if (open && !root?.contains(e.target as Node)) open = false;
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || !open) return;
    e.preventDefault();
    open = false;
    root?.querySelector('button')?.focus();
  }
</script>

<svelte:window onpointerdown={outside} />

<div class="root" bind:this={root} {onkeydown} role="presentation">
  <button class="open" aria-expanded={open} onclick={() => (open = !open)}>{@render button()}</button>
  {#if open}<div class="panel" role="dialog" aria-label={label}>{@render children()}</div>{/if}
</div>

<style>
  .root { position: relative; }
  .open { display: flex; align-items: center; gap: 6px; min-height: 34px; padding: 0 10px; border-radius: 8px; font-size: 0.9rem; color: var(--text-sub); }
  .open:hover, .open[aria-expanded='true'] { background: var(--hover); }
  .panel {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 15;
    width: 300px;
    max-height: 60vh;
    overflow-y: auto;
    padding: 8px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--bg);
    box-shadow: var(--shadow);
  }
  @media (pointer: coarse) {
    .open { min-height: 44px; }
  }
</style>
