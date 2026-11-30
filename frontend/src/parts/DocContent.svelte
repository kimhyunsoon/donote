<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { CalDoc, TableDoc } from '../lib/doc';
  import { docs } from '../stores/docs.svelte';
  import Markdown from './Markdown.svelte';

  interface Props {
    /** 표와 달력 전체는 틀마다 다르다 */
    table: Snippet<[TableDoc]>;
    cal: Snippet<[CalDoc]>;
  }
  let { table, cal }: Props = $props();

  const doc = $derived(docs.doc);
</script>

{#if doc === null}
  {#if docs.state === 'missing'}
    <p class="note">문서를 찾을 수 없어요</p>
  {:else if docs.state === 'error'}
    <div class="note">
      <p>{docs.error}</p>
      <button class="btn-line" onclick={() => void docs.retry()}>다시 시도</button>
    </div>
  {/if}
{:else if doc.kind === 'md'}
  <Markdown {doc} />
{:else if doc.data === null}
  <p class="note">형식이 맞지 않아 열 수 없는 문서예요</p>
{:else if doc.kind === 'table'}
  {@render table(doc)}
{:else}
  {@render cal(doc)}
{/if}

<style>
  .note { padding: 22vh 20px 0; text-align: center; color: var(--text-sub); }
  .note button { margin-top: 14px; color: var(--text); }
</style>
