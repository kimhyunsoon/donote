<script lang="ts">
  import { iconOf, numbersOf, titleOf } from '../lib/page';
  import { pages } from '../stores/pages.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';
  import PageEditor from '../edit/PageEditor.svelte';
  import BlockView from './BlockView.svelte';
  import SaveState from './SaveState.svelte';

  const page = $derived(pages.page);
  const editor = $derived(pages.editor);
  const numbers = $derived(numbersOf(editor?.blocks ?? []));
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
      <div class="body">
        {#each editor.blocks as b, i (b.id)}<BlockView {page} block={b} number={numbers[i] ?? 0} oncheck={() => editor.toggle(b.id)} />{/each}
      </div>
    </article>
  {/if}
{/if}

<style>
  h1 { margin-top: 10px; font-size: var(--fs-title); overflow-wrap: anywhere; }
  .body { margin-top: 10px; font-size: var(--fs-body); }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 20vh; color: var(--sub); }
</style>
