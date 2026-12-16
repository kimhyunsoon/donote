<script lang="ts">
  import { onMount } from 'svelte';
  import { hold, type Press } from '../../lib/hold';
  import { iconOf, titleOf } from '../../lib/page';
  import { library } from '../../stores/library.svelte';
  import { pages } from '../../stores/pages.svelte';
  import { href } from '../../stores/route.svelte';
  import { visits } from '../../stores/visits.svelte';
  import Emoji from '../../ui/Emoji.svelte';
  import PageHold from './PageHold.svelte';

  // 비운 채 떠난 새 페이지가 지워진 뒤에 읽는다
  onMount(() => void pages.settled().then(() => visits.load()));

  // 이름과 아이콘은 지금 트리의 것을 쓴다
  let held = $state.raw<Press<string> | null>(null);

  function heldAt(t: Element): { what: string; el: HTMLElement } | null {
    const a = t.closest<HTMLElement>('a[data-page]');
    return a?.dataset.page ? { what: a.dataset.page, el: a } : null;
  }

  const list = $derived(library.state === 'ready' ? visits.list.flatMap((p) => library.trail(p.id).slice(-1)).filter((n) => !n.broken) : []);
</script>

{#if list.length > 0}
  <section aria-label="최근 방문">
    <h2 class="sub">최근 방문</h2>
    <ul use:hold={{ find: heldAt, onhold: (p) => (held = p) }}>
      {#each list as p (p.id)}
        <li><a href={href({ name: 'page', id: p.id })} data-page={p.id}><Emoji of={iconOf(p)} size={22} /><span>{titleOf(p)}</span></a></li>
      {/each}
    </ul>
  </section>
{/if}

{#if held}
  {#key held}<PageHold press={held} onclose={() => (held = null)} />{/key}
{/if}

<style>
  section { margin-bottom: 28px; animation: in var(--t) var(--ease); }
  h2 { margin-bottom: 10px; font-size: var(--fs-small); font-weight: 500; }
  ul { display: flex; gap: 10px; margin: 0 -4px; padding: 4px 4px 8px; overflow-x: auto; scrollbar-width: thin; }
  /* 카드 높이는 가장 긴 이름에 맞추고 한 줄에 선 카드끼리 같게 늘린다 */
  li { display: flex; flex: 0 0 auto; }
  a { display: flex; flex-direction: column; justify-content: space-between; gap: 14px; width: 150px; padding: 14px; border: 1px solid var(--line); border-radius: var(--r2); background: var(--raise); transition: border-color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  a:active { transform: scale(var(--press)); }
  span { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; font-size: var(--fs-menu); font-weight: 600; line-height: 1.35; overflow-wrap: anywhere; }
  @keyframes in { from { opacity: 0; } }
  @media (hover: hover) {
    a:hover { border-color: var(--sub); }
  }
  @media (max-width: 1023.98px) {
    section { margin-bottom: 18px; }
    ul { gap: 8px; }
    a { width: 128px; padding: 12px; }
  }
  /* 꾹 누르면 페이지 메뉴가 뜬다. 기기의 링크 메뉴와 글 고르기는 띄우지 않는다 */
  @media (hover: none) {
    a { -webkit-touch-callout: none; -webkit-user-select: none; user-select: none; }
  }
</style>
