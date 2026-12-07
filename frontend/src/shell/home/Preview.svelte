<script lang="ts">
  import CheckMark from '../../parts/CheckMark.svelte';
  import CodeView from '../../parts/CodeView.svelte';
  import FileChip from '../../parts/FileChip.svelte';
  import PageLink from '../../parts/PageLink.svelte';
  import Pieces from '../../parts/Pieces.svelte';
  import { dateLabel } from '../../lib/dates';
  import { fileUrl, isImage } from '../../lib/files';
  import { marksOf } from '../../lib/outline';
  import { labelOf, money, own, piecesOf, type Page } from '../../lib/page';
  import { home, type Preview } from '../../stores/home.svelte';
  import Icon from '../../ui/Icon.svelte';

  let { preview }: { preview: Preview } = $props();

  // 글 조각이 가리키는 이름
  const names = $derived({ pages: home.data.pages, files: home.data.files, users: home.data.users } as unknown as Page);
  const marks = $derived(marksOf(preview.blocks));
</script>

<!-- 카드가 링크라서 안의 것은 누르지 않는다 -->
<div class="preview" inert>
  {#each preview.blocks as b, i (b.id)}
    <div class="lv{Math.min(marks[i]?.depth ?? 0, 3)}">
    {#if b.t === 'heading'}
      <p class="clamp head"><Pieces page={names} pieces={b.c} /></p>
    {:else if b.t === 'check'}
      <div class="line"><CheckMark checked={b.on} label={b.on ? '함' : '안 함'} /><span class="clamp grow"><Pieces page={names} pieces={b.c} /></span></div>
    {:else if b.t === 'bullet' || b.t === 'number'}
      <p class="clamp"><span class="num">{b.t === 'bullet' ? '•' : marks[i]?.marker}</span> <Pieces page={names} pieces={b.c} /></p>
    {:else if b.t === 'remind'}
      <div class="line"><Icon name="bell-ringing" size={18} /><span class="clamp grow"><span class="num">{dateLabel(b.at)}</span> <Pieces page={names} pieces={b.c} /></span></div>
    {:else if b.t === 'page' || b.t === 'pageref'}
      <div class="line"><PageLink page={own(home.data.pages, b.page)} /></div>
    {:else if b.t === 'file'}
      {@const file = own(home.data.files, b.file)}
      {#if b.as === 'thumb' && file && isImage(file)}<img src={fileUrl(b.file)} alt="" loading="lazy" />{:else}<div class="line"><FileChip id={b.file} {file} block /></div>{/if}
    {:else if b.t === 'table'}
      {@const t = own(preview.tables, b.table)}
      {#if t}
        {@const name = t.cols.find((c) => c.t === 'content')}
        {@const amounts = t.cols.filter((c) => c.t === 'money')}
        {@const main = amounts[0]}
        <div class="table">
          {#each t.rows as r (r.id)}
            {@const n = main ? own(r, main.id) : undefined}
            <div class="tr"><span class="one grow">{#if name}<Pieces page={names} pieces={piecesOf(own(r, name.id))} />{/if}</span>{#if typeof n === 'number'}<span class="num">{money(n)}</span>{/if}</div>
          {/each}
          {#if t.rows.length > 0}
            {#each amounts as c (c.id)}<div class="tr"><span class="grow">{amounts.length > 1 ? `${labelOf(c)} 합계` : '합계'}</span><span class="num">{money(own(t.sums, c.id) ?? 0)}</span></div>{/each}
          {/if}
        </div>
      {/if}
    {:else if b.t === 'toggle'}
      <p class="clamp"><span class="num">▸</span> <Pieces page={names} pieces={b.c} /></p>
    {:else if b.t === 'code'}
      <div class="code"><CodeView block={b} /></div>
    {:else if b.t !== 'upload'}
      <p class="clamp"><Pieces page={names} pieces={b.c} /></p>
    {/if}
    </div>
  {/each}
</div>

<style>
  .preview { min-width: 0; }
  .lv1 { padding-left: 14px; }
  .lv2 { padding-left: 28px; }
  .lv3 { padding-left: 42px; }
  .clamp { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .head { font-weight: 600; margin-top: 6px; }
  .line { display: flex; align-items: center; gap: 10px; min-height: 32px; }
  img { display: block; width: 100%; height: 140px; margin: 8px 0; object-fit: cover; border-radius: var(--r); }
  .table { margin: 4px 0; }
  /* 코드는 여섯 줄까지 보인다 */
  .code { margin: 6px 0; max-height: calc(6 * 1.6 * var(--fs-code) + 34px); overflow: hidden; }
  .tr { display: flex; align-items: center; gap: 12px; min-height: 34px; border-top: 1px solid var(--line); }
  .one { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .one :global(.pieces) { white-space: nowrap; }
</style>
