<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import type { IconName } from '../icons';
  import Icon from './Icon.svelte';

  interface Props extends HTMLInputAttributes {
    label: string;
    value: string;
    icon?: IconName;
    /** 오른쪽에 보이는 단축키 */
    hint?: string;
    el?: HTMLInputElement;
  }
  let { label, value = $bindable(), icon, hint, el = $bindable(), ...rest }: Props = $props();
</script>

<label class="field">
  {#if icon}<Icon name={icon} />{/if}
  <input bind:this={el} bind:value aria-label={label} placeholder={label} {...rest} />
  {#if hint}<span class="key">{hint}</span>{/if}
</label>

<style>
  .field { display: flex; align-items: center; gap: 10px; min-height: 46px; padding: 0 14px; border: 1px solid var(--line); border-radius: var(--r2); }
  .field:focus-within { border-color: var(--ink); box-shadow: inset 0 0 0 0.5px var(--ink); }
  input { flex: 1; min-width: 0; height: 44px; padding: 0; border: 0; background: none; outline: none; }
  input::-webkit-search-cancel-button { display: none; }
</style>
