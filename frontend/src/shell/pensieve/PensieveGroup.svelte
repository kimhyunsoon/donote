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
  /* 놓인 자리의 바탕을 그대로 쓰고 테두리로 단추임을 보인다 */
  .go { --edge: color-mix(in srgb, var(--ink) 5%, var(--panel)); display: flex; align-items: center; gap: 8px; margin: 0 8px 10px; min-height: 40px; padding: 0 12px; border: 1px solid var(--edge); border-radius: var(--r); background: transparent; color: var(--ink); font-size: var(--fs-small); font-weight: 600; transition: background-color var(--t-fast) var(--ease); }
  .here { background: var(--edge); }
  @media (hover: hover) {
    .go:hover { background: var(--edge); }
  }
  @media (pointer: coarse) {
    .go { min-height: 44px; }
  }
</style>
