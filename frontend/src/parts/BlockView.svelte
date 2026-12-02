<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { isImage } from '../lib/files';
  import { own, type Block, type Page } from '../lib/page';
  import type { CellAt } from '../lib/table';
  import CheckBox from '../ui/CheckBox.svelte';
  import Icon from '../ui/Icon.svelte';
  import CheckMark from './CheckMark.svelte';
  import Fold from './Fold.svelte';
  import FileChip from './FileChip.svelte';
  import PageLink from './PageLink.svelte';
  import Pieces from './Pieces.svelte';
  import Thumb from './Thumb.svelte';
  import UploadRow from './UploadRow.svelte';
  import TableMobile from './TableMobile.svelte';

  interface Props {
    page: Page;
    block: Block;
    /** 들여쓰기 단계 */
    depth: number;
    /** 번호 리스트의 표시 */
    marker: string;
    /** 토글이 펼쳐졌는지 */
    open?: boolean;
    /** 토글을 접고 펼 수 있을 때 */
    onfold?: () => void;
    /** 체크박스를 누를 수 있을 때 */
    oncheck?: () => void;
    /** 표의 상태를 누를 수 있을 때 */
    oncell?: (at: CellAt, on: boolean) => void;
  }
  let { page, block, depth, marker, open = false, onfold, oncheck, oncell }: Props = $props();

  // 읽지 못한 이미지는 파일로 보인다
  let failed = $state<string | null>(null);
</script>

{#if block.t === 'heading'}
  <svelte:element this={`h${block.level + 1}`} class="blk disp h{block.level} in{depth}"><Pieces {page} pieces={block.c} /></svelte:element>
{:else if block.t === 'check'}
  <div class="blk item in{depth}">
    <span class="mark">
      {#if oncheck}<CheckBox checked={block.on} label={block.on ? '함' : '안 함'} onchange={oncheck} />{:else}<CheckMark checked={block.on} label={block.on ? '함' : '안 함'} />{/if}
    </span>
    <span class="grow" class:off={block.on}><Pieces {page} pieces={block.c} /></span>
  </div>
{:else if block.t === 'bullet' || block.t === 'number'}
  <div class="blk item list in{depth}">
    {#if block.t === 'bullet'}<span class="mark dot s{depth % 3}"></span>{:else}<span class="num mk">{marker}</span>{/if}
    <span class="grow"><Pieces {page} pieces={block.c} /></span>
  </div>
{:else if block.t === 'toggle'}
  <div class="blk item list in{depth}">
    <span class="mark">{#if onfold}<Fold {open} onclick={onfold} />{:else}<span class="tri"></span>{/if}</span>
    <span class="grow"><Pieces {page} pieces={block.c} /></span>
  </div>
{:else if block.t === 'remind'}
  <div class="blk item in{depth}">
    <span class="mark"><Icon name="bell-ringing" /></span>
    <span class="grow"><span class="num when">{dateLabel(block.at)}</span><span class="sub"><Pieces {page} pieces={block.c} /></span></span>
  </div>
{:else if block.t === 'page' || block.t === 'pageref'}
  <div class="blk in{depth}"><PageLink page={own(page.pages, block.page)} /></div>
{:else if block.t === 'file'}
  {@const file = own(page.files, block.file)}
  <div class="blk in{depth}">
    {#if block.as === 'thumb' && file && isImage(file) && failed !== block.file}
      <div class="thumb"><Thumb id={block.file} {file} width={block.w} onfail={() => (failed = block.file)} /></div>
    {:else}
      <FileChip id={block.file} {file} block />
    {/if}
  </div>
{:else if block.t === 'upload'}
  <div class="blk in{depth}"><UploadRow up={block.up} /></div>
{:else if block.t === 'table'}
  {@const table = own(page.tables, block.table)}
  <div class="blk table in{depth}">
    {#if !table}
      <p class="sub">형식이 맞지 않아 열 수 없는 표예요</p>
    {:else}
      <TableMobile {page} {block} {table} oncheck={oncell} />
    {/if}
  </div>
{:else}
  <p class="blk text in{depth}"><Pieces {page} pieces={block.c} /></p>
{/if}

<style>
  .h1 { margin-top: 26px; }
  .h2 { margin-top: 16px; }
  .h3 { margin-top: 10px; }
  .item { display: flex; align-items: flex-start; gap: 10px; }
  .list { gap: 8px; }
  .mark { display: grid; place-items: center; height: 1.65em; flex-shrink: 0; }
  .tri { border: 5px solid transparent; border-left: 7px solid currentColor; border-right: 0; }
  .when { margin-right: 10px; }
  .text { min-height: calc(1.65em + 10px); }
  .table { padding: 10px 0 14px; }
  .thumb { width: fit-content; max-width: 100%; }
</style>
