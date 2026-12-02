<script lang="ts">
  import { plainOf } from '../lib/blocks';
  import { keepPlace } from '../lib/keep-place';
  import { flip } from '../lib/motion';
  import { hiddenOf, marksOf } from '../lib/outline';
  import { iconOf, titleOf } from '../lib/page';
  import { prefs } from '../stores/prefs.svelte';
  import { lit } from '../stores/lit.svelte';
  import { pages } from '../stores/pages.svelte';
  import { spots } from '../stores/spot.svelte';
  import { tick, untrack } from 'svelte';
  import { viewport } from '../stores/viewport.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';
  import ConflictChoice from '../ui/ConflictChoice.svelte';
  import PageEditor from '../edit/PageEditor.svelte';
  import BlockView from './BlockView.svelte';
  import SaveState from './SaveState.svelte';
  import TableClashes from './TableClashes.svelte';

  const page = $derived(pages.page);
  const editor = $derived(pages.editor);
  const marks = $derived(marksOf(editor?.blocks ?? []));
  const hidden = $derived(hiddenOf(editor?.blocks ?? [], (id) => prefs.opened.has(id)));

  // 고를 것이 있거나 비추는 블럭은 접힌 채 두지 않는다
  $effect(() => {
    const e = editor;
    if (!e) return;
    const ids = [...e.conflicts.keys(), ...lit.blocks];
    untrack(() => ids.forEach((id) => prefs.reveal(e.blocks, id)));
  });

  /** 접고 펼 때 안쪽은 나타나거나 사라지고 아래는 자리를 옮긴다 */
  function fold(id: string): void {
    const play = list ? flip(list, 'data-block', { enter: true, exit: true }) : undefined;
    prefs.setOpened(id, !prefs.opened.has(id));
    void tick().then(() => play?.());
  }

  let list: HTMLElement | undefined = $state();

  $effect(() => {
    if (editor) void spots.show();
  });

  // 읽는 동안 다른 곳의 변경이 들어와도 보던 자리를 지킨다
  $effect(() => {
    const e = editor;
    const el = list;
    if (!e || !el) return;
    const around = (): (() => void) => {
      const place = keepPlace(el);
      return () => void tick().then(place);
    };
    e.around = around;
    return () => {
      if (e.around === around) e.around = null;
    };
  });
</script>

{#if page === null}
  {#if pages.state === 'missing'}
    <p class="note">페이지를 찾을 수 없어요</p>
  {:else if pages.state === 'error'}
    <div class="note">
      <p>{pages.error}</p>
      <Button onclick={() => void pages.retry()}>다시 시도</Button>
    </div>
  {/if}
{:else if !editor}
  <p class="note">형식이 맞지 않아 열 수 없는 페이지예요</p>
{:else}
  <SaveState {editor} />
  {#if viewport.desktop}
    {#key editor}<PageEditor {editor} />{/key}
  {:else}
    <article>
      <Icon name={iconOf(page)} size={42} />
      <h1 class="disp">{titleOf(page)}</h1>
      <div class="body" bind:this={list}>
        {#each editor.blocks as b, i (b.id)}
          {#if !hidden.has(b.id)}
          {@const conflict = editor.conflicts.get(b.id)}
          <div data-block={b.id} class:lit={lit.blocks.has(b.id)}>
            {#if conflict}
              <ConflictChoice mine={plainOf(b) ?? ''} saved={plainOf(conflict.saved)} savedAt={page.at} onpick={(w) => editor.resolve(b.id, w)} />
            {:else}
              {#if b.t === 'table'}<TableClashes {editor} table={b.table} />{/if}
              <BlockView {page} block={b} depth={marks[i]?.depth ?? 0} marker={marks[i]?.marker ?? ''} open={prefs.opened.has(b.id)} onfold={() => fold(b.id)} oncheck={() => editor.toggle(b.id)} oncell={(at, on) => editor.setCell(at, on)} />
            {/if}
          </div>
          {/if}
        {/each}
      </div>
    </article>
  {/if}
{/if}

<style>
  h1 { margin-top: 10px; font-size: var(--fs-title); overflow-wrap: anywhere; }
  .body { margin-top: 10px; font-size: var(--fs-body); }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 20vh; color: var(--sub); }
</style>
