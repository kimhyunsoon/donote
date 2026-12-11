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
  /* 라이트는 떠 있는 면의 바탕(흰색)과 테두리로 단추임을 보인다. 사이드바보다 밝고 흰 시트에서는 테두리만 보인다 */
  .go { --edge: color-mix(in srgb, var(--ink) 5%, var(--panel)); display: flex; align-items: center; gap: 8px; margin: 0 8px 10px; min-height: 40px; padding: 0 12px; border: 1px solid var(--edge); border-radius: var(--r); background: var(--raise); color: var(--ink); font-size: var(--fs-small); font-weight: 600; transition: background-color var(--t-fast) var(--ease); }
  .here { background: var(--edge); }
  @media (hover: hover) {
    .go:hover { background: var(--edge); }
  }
  /* 다크는 테두리가 바탕에 묻히므로 놓인 자리보다 어둡게 깔아 단추로 보이게 한다. 사이드바와 시트의 바탕이 달라 검정을 겹친다 */
  :global(:root[data-theme='dark']) .go { background: rgb(0 0 0 / 0.2); }
  :global(:root[data-theme='dark']) .here { background: rgb(0 0 0 / 0.32); }
  @media (hover: hover) {
    :global(:root[data-theme='dark']) .go:hover { background: rgb(0 0 0 / 0.32); }
  }
  @media (pointer: coarse) {
    .go { min-height: 44px; }
  }
</style>
