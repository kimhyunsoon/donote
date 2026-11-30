<script lang="ts">
  import CheckMark from './CheckMark.svelte';

  let { checked, label, onset }: { checked: boolean; label: string; onset: (checked: boolean) => void } = $props();
</script>

<button role="checkbox" aria-checked={checked} aria-label={label} onclick={() => onset(!checked)}><CheckMark {checked} decorative /></button>

<style>
  /* 글 사이에 놓여도 자리를 넓히지 않고 누르는 곳만 넓힌다 */
  button { display: inline-grid; place-items: center; width: 33px; height: 33px; margin: -8px; border-radius: 8px; vertical-align: middle; }
  @media (hover: hover) {
    button:hover { background: var(--hover); }
  }
  @media (pointer: coarse), (max-width: 1023.98px) {
    button { width: 45px; height: 45px; margin: -14px; }
  }
</style>
