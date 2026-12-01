<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { fileUrl, isImage } from '../lib/files';
  import { own, type Block, type Page } from '../lib/page';
  import { viewport } from '../stores/viewport.svelte';
  import CheckBox from '../ui/CheckBox.svelte';
  import Icon from '../ui/Icon.svelte';
  import CheckMark from './CheckMark.svelte';
  import FileChip from './FileChip.svelte';
  import PageLink from './PageLink.svelte';
  import Pieces from './Pieces.svelte';
  import TableCards from './TableCards.svelte';
  import TableView from './TableView.svelte';

  interface Props {
    page: Page;
    block: Block;
    /** 번호 목록에서 몇 번째인지 */
    number: number;
    /** 체크박스를 누를 수 있을 때 */
    oncheck?: () => void;
  }
  let { page, block, number, oncheck }: Props = $props();

  // 읽지 못한 이미지는 파일로 보인다
  let failed = $state<string | null>(null);
</script>

{#if block.t === 'heading'}
  <svelte:element this={`h${block.level + 1}`} class="blk disp h{block.level}"><Pieces {page} pieces={block.c} /></svelte:element>
{:else if block.t === 'check'}
  <div class="blk item">
    <span class="mark">
      {#if oncheck}<CheckBox checked={block.on} label={block.on ? '함' : '안 함'} onchange={oncheck} />{:else}<CheckMark checked={block.on} label={block.on ? '함' : '안 함'} />{/if}
    </span>
    <span class="grow" class:off={block.on}><Pieces {page} pieces={block.c} /></span>
  </div>
{:else if block.t === 'bullet' || block.t === 'number'}
  <div class="blk item list">
    <span class="num">{block.t === 'bullet' ? '-' : `${number}.`}</span>
    <span class="grow"><Pieces {page} pieces={block.c} /></span>
  </div>
{:else if block.t === 'remind'}
  <div class="blk item">
    <span class="mark"><Icon name="bell-ringing" /></span>
    <span class="grow"><span class="num when">{dateLabel(block.at)}</span><span class="sub"><Pieces {page} pieces={block.c} /></span></span>
  </div>
{:else if block.t === 'page' || block.t === 'pageref'}
  <div class="blk"><PageLink page={own(page.pages, block.page)} /></div>
{:else if block.t === 'file'}
  {@const file = own(page.files, block.file)}
  <div class="blk">
    {#if block.as === 'thumb' && file && isImage(file) && failed !== block.file}
      <a class="thumb" href={fileUrl(block.file)} target="_blank" rel="noopener noreferrer" aria-label="{file.name} 크게 보기">
        <img src={fileUrl(block.file)} alt={file.name} loading="lazy" style:width={block.w ? `${block.w}px` : undefined} onerror={() => (failed = block.file)} />
      </a>
    {:else}
      <FileChip id={block.file} {file} block />
    {/if}
  </div>
{:else if block.t === 'table'}
  {@const table = own(page.tables, block.table)}
  <div class="blk table">
    {#if !table}
      <p class="sub">형식이 맞지 않아 열 수 없는 표예요</p>
    {:else if viewport.desktop}
      <TableView {page} {table} />
    {:else}
      <TableCards {page} {table} />
    {/if}
  </div>
{:else}
  <p class="blk text"><Pieces {page} pieces={block.c} /></p>
{/if}

<style>
  .h1 { margin-top: 26px; }
  .h2 { margin-top: 16px; }
  .h3 { margin-top: 10px; }
  .item { display: flex; align-items: flex-start; gap: 10px; }
  .list { gap: 8px; }
  .mark { display: grid; place-items: center; height: 1.65em; flex-shrink: 0; }
  .when { margin-right: 10px; }
  .text { min-height: calc(1.65em + 10px); }
  .table { padding: 10px 0 14px; }
  .thumb { display: inline-block; max-width: 100%; }
  img { display: block; max-width: 100%; border-radius: var(--r); }
</style>
