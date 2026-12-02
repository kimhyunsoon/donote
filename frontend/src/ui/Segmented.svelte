<script lang="ts" generics="T extends string">
  interface Props {
    label: string;
    options: readonly { value: T; label: string; disabled?: boolean }[];
    value: T;
    onchange: (value: T) => void;
  }
  let { label, options, value, onchange }: Props = $props();

  let root: HTMLElement | undefined = $state();

  function onkeydown(e: KeyboardEvent): void {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (step === 0) return;
    e.preventDefault();
    const free = options.filter((o) => !o.disabled);
    const next = free[(free.findIndex((o) => o.value === value) + step + free.length) % free.length];
    if (!next) return;
    onchange(next.value);
    root?.querySelectorAll('button')[options.indexOf(next)]?.focus();
  }
</script>

<div class="seg" role="radiogroup" aria-label={label} tabindex="-1" bind:this={root} {onkeydown}>
  {#each options as o (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={o.value === value}
      class:on={o.value === value}
      tabindex={o.value === value ? 0 : -1}
      disabled={o.disabled}
      onclick={() => onchange(o.value)}>{o.label}</button
    >
  {/each}
</div>

<style>
  .seg { display: inline-flex; gap: 2px; border: 1px solid var(--line); border-radius: var(--r); padding: 3px; flex-shrink: 0; }
  button { padding: 0 14px; border-radius: calc(var(--r) - 2px); min-height: max(32px, calc(var(--tap) - 8px)); color: var(--sub); white-space: nowrap; transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .on { background: var(--sel); color: var(--ink); font-weight: 600; }
  button:disabled { opacity: 0.4; }
</style>
