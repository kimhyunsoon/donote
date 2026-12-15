<script lang="ts">
  import { arrive } from '../lib/motion';
  import { pages } from '../stores/pages.svelte';
  import { spots } from '../stores/spot.svelte';
  import Button from '../ui/Button.svelte';
  import PageEditor from '../edit/PageEditor.svelte';
  import PageMemories from './PageMemories.svelte';
  import SaveState from './SaveState.svelte';

  const page = $derived(pages.page);
  const editor = $derived(pages.editor);

  $effect(() => {
    if (editor) void spots.show();
  });
</script>

{#if page === null}
  {#if pages.state === 'missing'}
    <p class="note">페이지를 찾을 수 없어요.</p>
  {:else if pages.state === 'error'}
    <div class="note">
      <p>{pages.error}</p>
      <Button onclick={() => void pages.retry()}>다시 시도</Button>
    </div>
  {/if}
{:else if !editor}
  <p class="note">형식이 맞지 않아 열 수 없는 페이지예요.</p>
{:else}
  <SaveState {editor} />
  <!-- 받기를 기다린 페이지만 옅게 나타난다. 바로 그린 페이지가 옅어지면 깜빡여 보인다 -->
  {#key editor}<div in:arrive|global={{ now: pages.instant }}><PageEditor {editor}>{#snippet footer()}<PageMemories page={page.id} />{/snippet}</PageEditor></div>{/key}
{/if}

<style>
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 20vh; color: var(--sub); }
</style>
