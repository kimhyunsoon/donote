<script lang="ts">
  import { hiddenOf, marksOf } from '../../lib/outline';
  import type { Block, Page, PageName } from '../../lib/page';
  import BlockView from '../../parts/BlockView.svelte';
  import { library } from '../../stores/library.svelte';

  let { blocks }: { blocks: Block[] } = $props();

  /** 펼친 토글. 이 화면에서만 기억한다 */
  let opened = $state.raw<Set<string>>(new Set());

  const marks = $derived(marksOf(blocks));
  const hidden = $derived(hiddenOf(blocks, (id) => opened.has(id)));

  /** 본문이 가리키는 페이지의 이름은 페이지 목록에서 찾는다 */
  const page = $derived.by((): Page => {
    const pages: Record<string, PageName> = {};
    const add = (id: string): void => {
      const node = library.trail(id).at(-1);
      if (node?.id === id) pages[id] = { id, title: node.title, icon: node.icon };
    };
    for (const b of blocks) {
      if (b.t === 'pageref' || b.t === 'page') add(b.page);
      if ('c' in b) for (const p of b.c) if (typeof p === 'object' && 'page' in p) add(p.page);
    }
    return { id: '', title: '', icon: null, rev: '', at: null, path: [], blocks, tables: {}, pages, files: {}, users: {} };
  });

  function fold(id: string): void {
    const next = new Set(opened);
    if (!next.delete(id)) next.add(id);
    opened = next;
  }
</script>

<div class="body">
  {#each blocks as b, i (b.id)}
    {#if !hidden.has(b.id)}
      <BlockView {page} block={b} depth={marks[i]?.depth ?? 0} marker={marks[i]?.marker ?? ''} open={opened.has(b.id)} onfold={b.t === 'toggle' ? () => fold(b.id) : undefined} />
    {/if}
  {/each}
</div>
