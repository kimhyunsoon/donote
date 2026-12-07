<script lang="ts">
  import { onMount } from 'svelte';
  import { fade } from '../lib/motion';
  import { hiddenOf, marksOf } from '../lib/outline';
  import { iconOf, own, titleOf, type Page } from '../lib/page';
  import BlockView from '../parts/BlockView.svelte';
  import Button from '../ui/Button.svelte';
  import Emoji from '../ui/Emoji.svelte';
  import Logo from '../ui/Logo.svelte';
  import ShareCalendar from './ShareCalendar.svelte';
  import ShareTable from './ShareTable.svelte';

  let { token }: { token: string } = $props();

  let page = $state.raw<Page | null>(null);
  let status = $state<'loading' | 'missing' | 'error' | 'ready'>('loading');
  /** 펼친 토글. 이 화면에서만 기억한다 */
  let opened = $state.raw<Set<string>>(new Set());

  const blocks = $derived(page?.blocks ?? []);
  const marks = $derived(marksOf(blocks));
  const hidden = $derived(hiddenOf(blocks, (id) => opened.has(id)));

  async function load(): Promise<void> {
    status = 'loading';
    try {
      // 로그인한 브라우저에서 열어도 로그인하지 않은 사람과 같게 본다
      const res = await fetch(`/api/share/${token}`, { credentials: 'omit', cache: 'no-store' });
      if (res.status === 404) {
        status = 'missing';
        return;
      }
      if (!res.ok) throw new Error(String(res.status));
      const got = (await res.json()) as Omit<Page, 'id' | 'rev' | 'at' | 'path'>;
      page = { ...got, id: '', rev: '', at: null, path: [] };
      document.title = `${titleOf(page)} - donote`;
      status = 'ready';
    } catch {
      status = 'error';
    }
  }

  function fold(id: string): void {
    const next = new Set(opened);
    if (!next.delete(id)) next.add(id);
    opened = next;
  }

  onMount(() => void load());
</script>

<div class="scroll" data-scroll>
<div class="share">
  <header><Logo size={24} /></header>
  {#if status === 'ready' && page}
    <article in:fade>
      <div class="top"><Emoji of={iconOf(page)} size={56} /></div>
      <h1 class="disp">{titleOf(page)}</h1>
      {#if page.blocks === null}
        <p class="note">형식이 맞지 않아 열 수 없는 페이지예요.</p>
      {:else}
        <div class="body">
          {#each page.blocks as b, i (b.id)}
            {#if !hidden.has(b.id)}
              {@const depth = marks[i]?.depth ?? 0}
              {#if b.t === 'table'}
                {@const table = own(page.tables, b.table)}
                <div class="blk in{depth}">
                  {#if !table}<p class="sub">열 수 없는 표예요.</p>{:else if b.view === 'calendar'}<ShareCalendar {page} {table} />{:else}<ShareTable {page} {table} />{/if}
                </div>
              {:else}
                <BlockView {page} block={b} {depth} marker={marks[i]?.marker ?? ''} open={opened.has(b.id)} onfold={b.t === 'toggle' ? () => fold(b.id) : undefined} />
              {/if}
            {/if}
          {/each}
        </div>
      {/if}
    </article>
  {:else if status === 'missing'}
    <p class="note" in:fade>열 수 없는 주소예요. 공유가 꺼졌거나 페이지가 없어졌어요.</p>
  {:else if status === 'error'}
    <div class="note" in:fade>
      <p>페이지를 불러오지 못했어요.</p>
      <Button onclick={() => void load()}>다시 시도</Button>
    </div>
  {/if}
</div>
</div>

<style>
  /* 앱 전체가 굴리지 않으므로 공유 화면은 스스로 굴린다 */
  .scroll { position: fixed; inset: 0; overflow-y: auto; overscroll-behavior: contain; padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); }
  .share { width: min(100%, calc(var(--page) + 2 * var(--gutter))); margin: 0 auto; padding: 0 var(--gutter) 80px; }
  header { display: flex; align-items: center; height: 64px; }
  .top { padding-top: 24px; }
  h1 { margin-top: 10px; font-size: var(--fs-title); overflow-wrap: anywhere; }
  .body { margin-top: 12px; }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 20vh; color: var(--sub); text-align: center; }
</style>
