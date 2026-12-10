<script lang="ts">
  import { flip } from 'svelte/animate';
  import { sizeLabel } from '../lib/files';
  import { duration, leave } from '../lib/motion';
  import { downloads, type Download } from '../stores/downloads.svelte';
  import { toast } from '../stores/toast.svelte';
  import Bar from '../ui/Bar.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';

  const part = (d: Download): number | null => (d.bytes !== null && d.total !== null ? d.bytes / d.total : null);

  function amount(d: Download): string {
    if (d.bytes === null) return d.total === null ? '' : sizeLabel(d.total);
    return d.total === null ? sizeLabel(d.bytes) : `${sizeLabel(Math.min(d.bytes, d.total))} / ${sizeLabel(d.total)}`;
  }

  async function open(d: Download, folder: boolean): Promise<void> {
    if (!(await downloads.open(d, folder))) toast.show('파일을 찾지 못했어요.');
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="cards" onpointerenter={() => downloads.hold(true)} onpointerleave={() => downloads.hold(false)}>
  {#each downloads.list as d (d.key)}
    <div class="pop card" role="status" animate:flip={{ duration: duration('--t') }} out:leave={{ kind: 'toast' }}>
      <div class="head">
        <Icon name={d.state === 'failed' ? 'file' : 'download-simple'} size={18} />
        <span class="name grow">{d.name}</span>
        {#if d.state !== 'going'}<Button small variant="ghost" icon="x" aria-label="닫기" onclick={() => downloads.dismiss(d.key)} />{/if}
      </div>
      {#if d.state === 'going'}
        <div class="line"><span class="grow sub">받는 중</span><span class="num sub">{amount(d)}</span></div>
        <Bar value={part(d)} label="{d.name} 받는 중" />
      {:else if d.state === 'done'}
        <div class="line"><span class="grow sub">다운로드 폴더에 받았어요</span><span class="num sub">{amount(d)}</span></div>
        {#if d.open}
          <div class="acts">
            <Button small onclick={() => void open(d, false)}>파일 열기</Button>
            <Button small onclick={() => void open(d, true)}>폴더 열기</Button>
          </div>
        {/if}
      {:else}
        <div class="line"><span class="grow danger">받지 못했어요</span></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .cards { display: flex; flex-direction: column; gap: 12px; }
  .card { display: flex; flex-direction: column; gap: 8px; padding: 12px 10px 14px 18px; font-size: var(--fs-menu); animation: toast-in var(--t-pop) var(--ease-pop); }
  .head { display: flex; align-items: center; gap: 8px; min-height: 28px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  .line { display: flex; gap: 10px; padding-right: 8px; font-size: var(--fs-small); }
  .sub { color: var(--sub); }
  .acts { display: flex; gap: 8px; }
  .card :global(.bar) { margin-right: 8px; }
</style>
