<script lang="ts" generics="T extends string">
  import type { IconName } from '../icons';
  import Icon from './Icon.svelte';

  interface Props {
    label: string;
    options: readonly { value: T; label: string; icon?: IconName; disabled?: boolean }[];
    value: T;
    onchange: (value: T) => void;
    /** 양 끝이 완전히 둥글다 */
    round?: boolean;
    /** 제목 옆에 놓는 작은 크기 */
    small?: boolean;
  }
  let { label, options, value, onchange, round = false, small = false }: Props = $props();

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

<div class="seg" class:round class:small role="radiogroup" aria-label={label} tabindex="-1" bind:this={root} {onkeydown}>
  {#each options as o (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={o.value === value}
      class:on={o.value === value}
      tabindex={o.value === value ? 0 : -1}
      disabled={o.disabled}
      onclick={() => onchange(o.value)}>{#if o.icon}<Icon name={o.icon} size={16} />{/if}{o.label}</button
    >
  {/each}
</div>

<style>
  .seg { display: inline-flex; gap: 2px; border: 1px solid var(--line); border-radius: var(--r); padding: 3px; flex-shrink: 0; }
  button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; padding: 0 14px; border-radius: calc(var(--r) - 2px); min-height: max(32px, calc(var(--tap) - 8px)); color: var(--sub); white-space: nowrap; transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .round { border-radius: 999px; padding: 4px; }
  .round button { border-radius: 999px; }
  .small { padding: 3px; }
  .small button { min-height: max(26px, calc(var(--tap) - 10px)); padding: 0 11px; font-size: var(--fs-small); }
  .on { background: var(--sel); color: var(--ink); font-weight: 600; }
  button:disabled { opacity: 0.4; }
</style>
