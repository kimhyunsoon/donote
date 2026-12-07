<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { iconOf, titleOf } from '../lib/page';
  import { href } from '../stores/route.svelte';
  import { search } from '../stores/search.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import Emoji from '../ui/Emoji.svelte';
  import TextField from '../ui/TextField.svelte';

  interface Props {
    /** 결과를 골랐을 때 */
    onpick: () => void;
    /** 열리자마자 찾는 칸에 초점을 둔다 */
    focus?: boolean;
  }
  let { onpick, focus = true }: Props = $props();

  let input: HTMLInputElement | undefined = $state();
  let wanted = $state(0);
  let list: HTMLElement | undefined = $state();

  const hits = $derived(search.active ? (search.hits ?? []) : []);
  const active = $derived(Math.min(wanted, hits.length - 1));

  // 시트는 자기 자리를 옮긴 뒤라야 초점을 잃지 않는다
  onMount(() => void (focus && tick().then(() => input?.focus())));

  async function onkeydown(e: KeyboardEvent): Promise<void> {
    if (e.isComposing) return;
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (step !== 0 && hits.length > 0) {
      e.preventDefault();
      wanted = (active + step + hits.length) % hits.length;
      await tick();
      list?.querySelector('.on')?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && hits.length > 0) {
      e.preventDefault();
      // 시트 안에서는 시트가 링크를 받아 닫힌 뒤에 옮겨 간다
      list?.querySelector<HTMLElement>('.on')?.click();
    }
  }
</script>

<TextField
  label="페이지와 내용 찾기"
  icon="magnifying-glass"
  type="search"
  hint={viewport.desktop ? 'Ctrl K' : undefined}
  enterkeyhint="search"
  bind:el={input}
  bind:value={
    () => search.query,
    (v) => {
      wanted = 0;
      search.set(v);
    }
  }
  {onkeydown}
/>
{#if search.active && (search.error || search.hits?.length === 0)}
  <p class="note">{search.error || '찾는 페이지가 없어요.'}</p>
{:else if hits.length > 0}
  <ul bind:this={list}>
    {#each hits as h, i (h.id)}
      <li>
        <a class:on={i === active} href={href({ name: 'page', id: h.id })} onpointermove={() => (wanted = i)} onclick={onpick}>
          <Emoji of={iconOf(h)} />
          <span class="grow">
            <span class="title">{titleOf(h)}</span>
            {#if h.snippet}<span class="snippet">{h.snippet}</span>{/if}
          </span>
        </a>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .note { padding: 18px 14px 10px; color: var(--sub); }
  ul { max-height: min(52vh, 480px); margin-top: 8px; overflow-y: auto; }
  a { display: flex; gap: 12px; min-height: var(--tap); padding: 8px 12px; border-radius: var(--r); }
  .on { background: var(--sel); }
  a > :global(.ic) { margin-top: 2px; }
  .title { display: block; }
  .snippet { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; font-size: var(--fs-small); line-height: 1.5; color: var(--sub); }
</style>
