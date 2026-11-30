<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { CalDoc, MdDoc, TableDoc } from '../lib/doc';
  import { docs } from '../stores/docs.svelte';

  interface Props {
    /** 종류마다 틀이 다르게 보여 준다 */
    md: Snippet<[MdDoc]>;
    table: Snippet<[TableDoc]>;
    cal: Snippet<[CalDoc]>;
  }
  let { md, table, cal }: Props = $props();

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
  {@render md(doc)}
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
