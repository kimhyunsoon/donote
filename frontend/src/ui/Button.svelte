<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import type { IconName } from '../icons';
  import Icon from './Icon.svelte';

  interface Props extends HTMLButtonAttributes {
    variant?: 'line' | 'primary' | 'danger' | 'ghost';
    small?: boolean;
    icon?: IconName;
    children?: Snippet;
    el?: HTMLButtonElement;
  }
  let { variant = 'line', small = false, icon, children, el = $bindable(), ...rest }: Props = $props();
</script>

<button bind:this={el} type="button" {...rest} class={variant} class:small class:square={!children}>
  {#if icon}<Icon name={icon} size={small ? 17 : 20} />{/if}{@render children?.()}
</button>

<style>
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-height: var(--tap);
    padding: 0 16px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    font-weight: 500;
    white-space: nowrap;
    flex-shrink: 0;
    transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease), opacity var(--t-fast) var(--ease), transform var(--t-fast) var(--ease);
  }
  button:active:enabled { transform: scale(var(--press)); }
  .small { min-height: max(32px, calc(var(--tap) - 8px)); padding: 0 12px; font-size: var(--fs-small); }
  .square { width: var(--tap); padding: 0; }
  .small.square { width: max(32px, calc(var(--tap) - 8px)); }
  .primary { background: var(--acc); border-color: transparent; color: var(--on); font-weight: 600; }
  .danger { background: var(--danger); border-color: transparent; color: var(--ond); font-weight: 600; }
  .ghost { border-color: transparent; color: var(--sub); }
  button:disabled { opacity: 0.4; }
  @media (hover: hover) {
    .line:hover:enabled, .ghost:hover:enabled { background: var(--sel); color: var(--ink); }
    .primary:hover:enabled, .danger:hover:enabled { opacity: 0.86; }
  }
</style>
