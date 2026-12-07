<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { arrive } from '../../lib/motion';
  import { home } from '../../stores/home.svelte';
  import { library } from '../../stores/library.svelte';
  import { pages } from '../../stores/pages.svelte';
  import { prefs } from '../../stores/prefs.svelte';
  import { viewport } from '../../stores/viewport.svelte';
  import Button from '../../ui/Button.svelte';
  import ListView from './ListView.svelte';
  import OpenView from './OpenView.svelte';
  import PreviewView from './PreviewView.svelte';
  import Recent from './Recent.svelte';

  // 떠난 페이지가 저장된 뒤의 이름과 순서를 본다
  onMount(() => void pages.settled().then(() => library.load()));

  // 페이지가 바뀌면 앞부분도 다시 읽는다
  $effect(() => {
    void library.tree.rev;
    untrack(() => void home.load());
  });
</script>

{#if library.state === 'error' && library.tree.nodes.length === 0}
  <div class="note">
    <p>{library.error}</p>
    <Button onclick={() => void library.load()}>다시 시도</Button>
  </div>
{:else if library.state === 'ready' && library.tree.nodes.length === 0}
  <p class="note">아직 페이지가 없어요.</p>
{:else}
  <div in:arrive|global>
    <Recent />
    {#if prefs.home === 'preview'}
      <PreviewView />
    {:else if viewport.desktop}
      <OpenView />
    {:else}
      <ListView />
    {/if}
  </div>
{/if}

<style>
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 20vh; color: var(--sub); }
</style>
