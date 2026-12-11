<script lang="ts">
  import { href, router } from '../../stores/route.svelte';
  import Icon from '../../ui/Icon.svelte';

  /** 트리 시트처럼 닫힌 뒤에 옮겨 가야 할 때 */
  let { away }: { away?: (run: () => void) => void } = $props();

  const here = $derived(router.current.name === 'pensieve' || router.current.name === 'memory');

  function go(e: MouseEvent): void {
    if (!away) return;
    e.preventDefault();
    away(() => router.go({ name: 'pensieve' }));
  }
</script>

<a class="go" class:here href={href({ name: 'pensieve' })} aria-current={here ? 'page' : undefined} onclick={go}>
  <Icon name="brain" size={18} />
  <span>Pensieve</span>
</a>

<style>
  /* 페이지가 아니라는 것이 보이게 바탕을 트리보다 조금 짙게(다크는 밝게) 둔다 */
  .go { display: flex; align-items: center; gap: 8px; margin: 0 8px 10px; min-height: 40px; padding: 0 12px; border-radius: var(--r); background: color-mix(in srgb, var(--ink) 5%, var(--panel)); color: var(--ink); font-size: var(--fs-small); font-weight: 600; transition: background-color var(--t-fast) var(--ease); }
  .here { background: color-mix(in srgb, var(--ink) 10%, var(--panel)); }
  @media (hover: hover) {
    .go:hover { background: color-mix(in srgb, var(--ink) 10%, var(--panel)); }
  }
  @media (pointer: coarse) {
    .go { min-height: 44px; }
  }
</style>
