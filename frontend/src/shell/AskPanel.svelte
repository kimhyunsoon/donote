<script lang="ts">
  import { untrack } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { dateLabel } from '../lib/dates';
  import { isActive, keptNote, noteOf, type Job } from '../lib/job';
  import { rise, unfold } from '../lib/motion';
  import { iconOf, titleOf } from '../lib/page';
  import { ask } from '../stores/ask.svelte';
  import { pages } from '../stores/pages.svelte';
  import { requests } from '../stores/requests.svelte';
  import Bar from '../ui/Bar.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';
  import AskBox from './AskBox.svelte';
  import ChangesView from './ChangesView.svelte';

  let { onclose }: { onclose: () => void } = $props();

  let list = $state.raw<Job[] | null>(null);
  let more = $state(false);
  let error = $state('');
  let shown = $state.raw<Job | null>(null);
  let busy = $state<number | null>(null);
  let root: HTMLElement | undefined = $state();
  let seq = 0;

  const page = $derived(ask.page);
  const place = $derived(page?.id ?? null);
  /** 끝나지 않은 것은 지금 상태로 보인다 */
  const rows = $derived.by(() => {
    const live = new Map(requests.active.map((j) => [j.id, j]));
    const known = new Set((list ?? []).map((j) => j.id));
    const fresh = requests.active.filter((j) => !known.has(j.id) && (place === null || j.page?.id === place)).reverse();
    return [...fresh, ...(list ?? []).map((j) => live.get(j.id) ?? j)];
  });

  async function load(id: string | null, before?: number): Promise<void> {
    const mine = ++seq;
    const query = new URLSearchParams();
    if (id !== null) query.set('page', id);
    if (before !== undefined) query.set('before', String(before));
    try {
      const got = await api<{ jobs: Job[]; more: boolean }>(`/api/jobs?${query}`);
      if (mine !== seq) return;
      list = before === undefined ? got.jobs : [...(list ?? []), ...got.jobs];
      more = got.more;
      error = '';
    } catch (e) {
      if (mine === seq) error = e instanceof ApiError ? e.message : '지난 요청을 불러오지 못했어요';
    }
  }

  $effect(() => {
    const id = place;
    void requests.version;
    untrack(() => void load(id));
  });

  async function send(): Promise<void> {
    if (await ask.send()) void load(place);
  }

  async function revert(j: Job): Promise<void> {
    busy = j.id;
    const done = await requests.revert(j);
    busy = null;
    if (done && shown?.id === j.id) shown = null;
  }

  function follow(j: Job): void {
    shown = null;
    ask.continue(j);
  }

  function note(j: Job): string {
    if (isActive(j)) return requests.stopping(j.id) ? '취소하는 중' : noteOf(j);
    if (j.status === 'reverted') return '되돌렸어요';
    if (j.status !== 'done') return j.error ?? '끝내지 못했어요';
    return [j.reply?.split('\n').find((l) => l.trim() !== '') ?? '', keptNote(j)].filter((x) => x !== '').join(' ');
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.isComposing || e.defaultPrevented) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (shown) back();
      else onclose();
      return;
    }
    // 글을 쓰는 중에는 커서를 옮기는 키다
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (step === 0 || (e.target as Element).closest('.line')) return;
    const all = [...(root?.querySelectorAll<HTMLElement>('.past button:not(:disabled), .line') ?? [])];
    e.preventDefault();
    all[Math.max(0, Math.min(all.length - 1, all.indexOf(document.activeElement as HTMLElement) + step))]?.focus();
  }

  function back(): void {
    const id = shown?.id;
    shown = null;
    requestAnimationFrame(() => root?.querySelector<HTMLElement>(`[data-changes="${id}"]`)?.focus());
  }
</script>

<div bind:this={root} role="presentation" {onkeydown}>
  {#if shown}
    {@const j = shown}
    <!-- 안의 것이 바뀌어도 키를 받는다 -->
    <div class="view" tabindex="-1" {@attach (el) => el.focus({ preventScroll: true })} in:rise>
      <div class="head">
        <Button small variant="ghost" icon="caret-left" aria-label="지난 요청으로" onclick={back} />
        <p class="grow title">{j.prompt}</p>
        <Button variant="ghost" onclick={() => follow(j)}>이어서 요청</Button>
        {#if j.status === 'done' && j.changed}<Button disabled={busy === j.id} onclick={() => void revert(j)}>되돌리기</Button>{/if}
      </div>
      <div class="changes"><ChangesView job={j} /></div>
    </div>
  {:else}
    <div class="box">
      {#if ask.follow}
        <div class="follow" transition:unfold>
          <span class="grow"><span class="sub">이어서</span> {ask.follow.prompt}</span>
          <Button small variant="ghost" icon="x" aria-label="새 요청으로" onclick={() => (ask.follow = null)} />
        </div>
      {/if}
      <div class="text"><AskBox focus placeholder="무엇을 바꿀까요. '/' 로 파일과 페이지 넣기" onsend={() => void send()} onescape={onclose} /></div>
      <div class="foot">
        {#if ask.follow}
          <span class="chip small">{#if ask.follow.page}<Icon name={iconOf(ask.follow.page)} size={16} /><span class="name">{titleOf(ask.follow.page)}</span>{:else}모든 페이지{/if}</span>
        {:else}
          {#key place}<span class="chip small" in:rise={{ by: 4 }}>{#if page}<Icon name={iconOf(page)} size={16} /><span class="name">{titleOf(page)}</span>{:else}모든 페이지{/if}</span>{/key}
          {#if pages.page}<Button small variant="ghost" onclick={() => (ask.everywhere = !ask.everywhere)}>{ask.everywhere ? '이 페이지로' : '모든 페이지로'}</Button>{/if}
        {/if}
        <span class="grow"></span>
        <span class="key">Ctrl Enter</span>
        <Button variant="primary" disabled={!ask.ready} onclick={() => void send()}>{ask.sending ? '보내는 중' : ask.uploading ? '올리는 중' : '보내기'}</Button>
      </div>
    </div>

    <div class="cap">{place === null ? '지난 요청' : '이 페이지의 지난 요청'}</div>
    {#if error}
      <p class="sub none">{error}</p>
    {:else if list && rows.length === 0}
      <p class="sub none">아직 요청이 없어요</p>
    {:else}
      <div class="past">
        {#each rows as j (j.id)}
          <div class="row" in:rise={{ by: 6 }}>
            <div class="grow">
              <div class="title">{j.prompt}</div>
              <div class="sub note"><span class="say" class:danger={j.status === 'failed' || j.status === 'conflict'}>{note(j)}</span>{#if j.at}<span class="num when">{dateLabel(j.at)}</span>{/if}</div>
              {#if isActive(j)}<div class="bar"><Bar value={null} label="처리 중" /></div>{/if}
            </div>
            {#if isActive(j)}
              <Button disabled={requests.stopping(j.id)} onclick={() => void requests.cancel(j.id)}>취소</Button>
            {:else}
              <Button variant="ghost" onclick={() => follow(j)}>이어서 요청</Button>
              {#if j.status === 'done' || j.status === 'reverted'}
                <Button data-changes={j.id} onclick={() => (shown = j)}>{j.changed ? '변경 보기' : '답변 보기'}</Button>
              {:else}
                <Button onclick={() => void requests.retry(j)}>다시 하기</Button>
              {/if}
              {#if j.status === 'done' && j.changed}<Button disabled={busy === j.id} onclick={() => void revert(j)}>되돌리기</Button>{/if}
            {/if}
          </div>
        {/each}
        {#if more}<div class="more"><Button variant="ghost" onclick={() => void load(place, list?.at(-1)?.id)}>더 보기</Button></div>{/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .box { border: 1.5px solid var(--ink); border-radius: 12px; padding: 14px 16px; }
  .text { min-height: 52px; max-height: 30vh; overflow-y: auto; font-size: var(--fs-body); }
  .text :global(.line) { min-height: 52px; }
  .foot { display: flex; align-items: center; gap: 10px; }
  .small { padding: 3px 10px; font-size: var(--fs-small); min-width: 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 240px; }
  .follow { display: flex; align-items: center; gap: 8px; margin: -4px 0 8px; font-size: var(--fs-small); }
  .follow .grow { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cap { padding: 18px 0 8px; }
  .row { display: flex; align-items: center; gap: 10px; min-height: 66px; padding: 10px 0; border-top: 1px solid var(--line); }
  .title { font-weight: 500; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; overflow-wrap: anywhere; }
  .note { display: flex; gap: 10px; font-size: var(--fs-small); }
  .say { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .when { flex-shrink: 0; }
  .bar { margin-top: 8px; }
  .none { padding: 18px 0 10px; border-top: 1px solid var(--line); }
  .more { display: flex; justify-content: center; border-top: 1px solid var(--line); padding-top: 8px; }
  .view { outline: none; }
  .head { display: flex; align-items: center; gap: 10px; padding-bottom: 12px; }
  .changes { border-top: 1px solid var(--line); padding-top: 14px; }
</style>
