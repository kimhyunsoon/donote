<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  interface Props extends HTMLInputAttributes {
    label: string;
    value: string;
    el?: HTMLInputElement;
  }
  let { label, value = $bindable(), el = $bindable(), ...rest }: Props = $props();
</script>

<!-- 상자 안에 여러 칸을 적을 때의 한 줄. 이름표의 폭이 같아 칸의 왼쪽이 맞는다 -->
<label>
  <span>{label}</span>
  <input bind:this={el} bind:value autocomplete="off" spellcheck="false" {...rest} />
</label>

<style>
  label { display: flex; align-items: center; gap: 12px; }
  span { flex: 0 0 104px; font-size: var(--fs-small); text-align: left; }
  input { flex: 1; min-width: 0; min-height: var(--tap); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); }
  input:focus-visible { outline: 2px solid var(--focus); outline-offset: -1px; }
</style>
