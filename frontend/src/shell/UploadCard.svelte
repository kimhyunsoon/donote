<script lang="ts">
  import { leave } from '../lib/motion';
  import { pages } from '../stores/pages.svelte';
  import { href } from '../stores/route.svelte';
  import { uploads } from '../stores/uploads.svelte';
  import Bar from '../ui/Bar.svelte';

  // 열린 페이지의 것은 그 자리에 보인다
  const away = $derived(uploads.list.filter((u) => u.state !== 'stopped' && u.state !== 'done' && u.owner !== pages.editor && u.owner.id !== ''));
  const failed = $derived(away.filter((u) => u.state === 'failed'));
  const part = $derived.by(() => {
    const total = away.reduce((n, u) => n + u.file.size, 0);
    return total === 0 ? 0 : away.reduce((n, u) => n + u.part * u.file.size, 0) / total;
  });
  const going = $derived(away.length - failed.length);
  const target = $derived(failed[0] ?? away[0]);
</script>

{#if target}
  <a class="pop" href={href({ name: 'page', id: target.owner.id })} out:leave={{ kind: 'toast' }}>
    {#if going > 0}
      <span class="line"><span class="grow">다른 페이지에 파일 {going}개 올리는 중</span><span class="num sub">{Math.round(part * 100)}%</span></span>
      <Bar value={part} label="다른 페이지에 올리는 중" />
    {/if}
    {#if failed.length > 0}<span class="line danger">올리지 못한 파일 {failed.length}개</span>{/if}
  </a>
{/if}

<style>
  .pop { display: block; width: 290px; padding: 14px 18px; font-size: var(--fs-menu); animation: toast-in var(--t-pop) var(--ease-pop); }
  .line { display: flex; gap: 10px; }
  .line + :global(.bar) { margin-top: 8px; }
</style>
