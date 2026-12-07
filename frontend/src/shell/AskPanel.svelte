<script lang="ts" module>
  import { ApiError, api } from '../lib/api';
  import type { Job } from '../lib/job';

  /** 곳마다 마지막으로 받은 지난 요청. 창이 목록을 가진 채 열려 열리는 중에 높이가 바뀌지 않는다 */
  const kept = new Map<string | null, { jobs: Job[]; more: boolean }>();

  function jobs(id: string | null, before?: number): Promise<{ jobs: Job[]; more: boolean }> {
    const query = new URLSearchParams();
    if (id !== null) query.set('page', id);
    if (before !== undefined) query.set('before', String(before));
    return api<{ jobs: Job[]; more: boolean }>(`/api/jobs?${query}`);
  }

  /** 창을 열기 전에 이곳의 지난 요청을 받아 둔다 */
  export async function warm(id: string | null): Promise<void> {
    if (kept.has(id)) return;
    try {
      kept.set(id, await jobs(id));
    } catch {
      // 받지 못하면 창을 열 때 다시 받는다
    }
  }
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { dateLabel } from '../lib/dates';
  import { isActive, keptNote, noteOf } from '../lib/job';
  import { duration, easing, flip, rise, unfold } from '../lib/motion';
  import { iconOf, titleOf } from '../lib/page';
  import { ask } from '../stores/ask.svelte';
  import { claude } from '../stores/claude.svelte';
  import { confirm } from '../stores/confirm.svelte';
  import { pages } from '../stores/pages.svelte';
  import { requests } from '../stores/requests.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import Bar from '../ui/Bar.svelte';
  import Button from '../ui/Button.svelte';
  import Emoji from '../ui/Emoji.svelte';
  import AskBox from './AskBox.svelte';
  import ChangesView from './ChangesView.svelte';
  import JobMenu, { type JobAction } from './JobMenu.svelte';

  interface Props {
    onclose: () => void;
    /** 열리자마자 쓰는 칸에 초점을 둔다 */
    focus?: boolean;
  }
  let { onclose, focus = true }: Props = $props();

  // 받아 둔 지난 요청은 처음 그릴 때부터 넣는다. 그린 뒤에 넣으면 창이 오르는 동안 줄마다 떠오른다
  const cached = kept.get(ask.page?.id ?? null);
  let list = $state.raw<Job[] | null>(cached?.jobs ?? null);
  let more = $state(cached?.more ?? false);
  let error = $state('');
  let shown = $state.raw<Job | null>(null);
  let busy = $state<number | null>(null);
  let root: HTMLElement | undefined = $state();
  let past: HTMLElement | undefined = $state();
  let seq = 0;

  const page = $derived(ask.page);
  const place = $derived(page?.id ?? null);
  /** 끝나지 않은 것은 지금 상태로 보인다 */
  const rows = $derived.by(() => {
    const live = new Map(requests.active.map((j) => [j.id, j]));
    const known = new Set((list ?? []).map((j) => j.id));
    const fresh = requests.active.filter((j) => !known.has(j.id) && (place === null || j.page?.id === place)).reverse();
    return [...fresh, ...(list ?? []).map((j) => live.get(j.id) ?? j)].filter((j) => !requests.removed(j.id));
  });

  async function load(id: string | null, before?: number): Promise<void> {
    const mine = ++seq;
    try {
      const got = await jobs(id, before);
      if (mine !== seq) return;
      // 받아 둔 것이 없어 처음 받은 목록으로 창이 자라면 한 번에 늘지 않고 떠 있는 창처럼 자란다
      const box = list === null ? root?.closest<HTMLElement>('.pop') : null;
      const from = box?.offsetHeight ?? 0;
      list = before === undefined ? got.jobs : [...(list ?? []), ...got.jobs];
      more = got.more;
      error = '';
      kept.set(id, { jobs: list, more });
      if (!box) return;
      // 새 줄을 그리는 첫 프레임은 무거워 움직임의 앞이 건너뛰어진다. 그동안 높이를 묶어 두고 그린 뒤에 자란다
      box.style.height = `${from}px`;
      await tick();
      requestAnimationFrame(() => {
        box.style.removeProperty('height');
        const to = box.offsetHeight;
        if (to > from) box.animate([{ height: `${from}px` }, { height: `${to}px` }], { duration: duration('--t-pop'), easing: easing('--ease-pop') });
      });
    } catch (e) {
      if (mine === seq) error = e instanceof ApiError ? e.message : '지난 요청을 불러오지 못했어요.';
    }
  }

  $effect(() => {
    const id = place;
    void requests.version;
    untrack(() => {
      const known = kept.get(id);
      if (known && list === null) {
        list = known.jobs;
        more = known.more;
      }
      void load(id);
    });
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

  function act(j: Job, what: JobAction): void {
    if (what === 'follow') follow(j);
    else if (what === 'retry') void requests.retry(j);
    else if (what === 'revert') void revert(j);
    else void remove(j);
  }

  async function remove(j: Job): Promise<void> {
    const detail =
      j.status === 'done' && j.changed ? '요청과 답변 기록만 지워요. 문서에 넣은 내용은 그대로 남고 더는 되돌릴 수 없어요.' : '요청과 답변 기록이 지워져요.';
    if (!(await confirm.ask({ title: '이 요청을 지울까요?', detail, action: '지우기', danger: true }))) return;
    const at = rows.findIndex((r) => r.id === j.id);
    const next = (rows[at + 1] ?? rows[at - 1])?.id;
    const play = past && !shown ? flip(past, 'data-job', { exit: true }) : undefined;
    // 창은 아래에 붙어 있어 줄이 빠지면 위 끝이 내려온다. 그 높이를 줄과 같은 움직임으로 줄여 아래의 줄이 제자리에 있게 한다
    const box = play ? root?.closest<HTMLElement>('.pop') : null;
    const from = box?.offsetHeight ?? 0;
    if (!(await requests.remove(j))) return;
    list = list?.filter((r) => r.id !== j.id) ?? null;
    if (shown?.id === j.id) shown = null;
    await tick();
    if (box && box.offsetHeight !== from) box.animate([{ height: `${from}px` }, { height: `${box.offsetHeight}px` }], { duration: duration('--t-slow'), easing: easing('--ease') });
    play?.();
    // 지운 줄에 있던 초점은 옆 줄로 옮긴다
    (root?.querySelector<HTMLElement>(`[data-job="${next}"] .more`) ?? root?.querySelector<HTMLElement>('.text .line'))?.focus({ preventScroll: true });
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
    if (step === 0 || (e.target as Element).closest('.text .line')) return;
    const all = [...(root?.querySelectorAll<HTMLElement>('.past button:not(:disabled), .text .line') ?? [])];
    e.preventDefault();
    all[Math.max(0, Math.min(all.length - 1, all.indexOf(document.activeElement as HTMLElement) + step))]?.focus();
  }

  function back(): void {
    const id = shown?.id;
    shown = null;
    requestAnimationFrame(() => root?.querySelector<HTMLElement>(`[data-changes="${id}"]`)?.focus());
  }
</script>

<div class="ask" bind:this={root} role="presentation" {onkeydown}>
  <!-- Claude 를 쓸 수 없으면 지난 요청만 보인다 -->
  {#if !claude.blocked}
    <div class="box">
      {#if ask.follow}
        <div class="follow" transition:unfold>
          <span class="grow"><span class="sub">이어서</span> {ask.follow.prompt}</span>
          <Button small variant="ghost" icon="x" aria-label="새 요청으로" onclick={() => (ask.follow = null)} />
        </div>
      {/if}
      <div class="text"><AskBox {focus} placeholder="Claude에게 요청 ('/'로 파일과 페이지 넣기)" onsend={() => void send()} onescape={onclose} /></div>
      <div class="foot">
        {#if ask.follow}
          <span class="chip small">{#if ask.follow.page}<Emoji of={iconOf(ask.follow.page)} size={16} /><span class="name">{titleOf(ask.follow.page)}</span>{:else}모든 페이지{/if}</span>
        {:else}
          {#key place}<span class="chip small" in:rise={{ by: 4 }}>{#if page}<Emoji of={iconOf(page)} size={16} /><span class="name">{titleOf(page)}</span>{:else}모든 페이지{/if}</span>{/key}
          {#if pages.page}<Button small variant="ghost" onclick={() => (ask.everywhere = !ask.everywhere)}>{ask.everywhere ? '이 페이지로' : '모든 페이지로'}</Button>{/if}
        {/if}
        <span class="grow"></span>
        {#if viewport.desktop}<span class="key">Ctrl Enter</span>{/if}
        <Button tiny variant="primary" disabled={!ask.ready} onclick={() => void send()}>{ask.sending ? '보내는 중' : ask.uploading ? '올리는 중' : '보내기'}</Button>
      </div>
    </div>
  {/if}

  <!-- 답변과 변경은 쓰는 칸 아래, 지난 요청 자리에 보인다 -->
  {#if shown}
    {@const j = shown}
    <!-- 안의 것이 바뀌어도 키를 받는다 -->
    <div class="view" class:top={claude.blocked} tabindex="-1" {@attach (el) => el.focus({ preventScroll: true })} in:rise>
      <div class="head">
        <Button small variant="ghost" icon="caret-left" aria-label="지난 요청으로" onclick={back} />
        <p class="grow title">{j.prompt}</p>
        {#if j.status === 'done' && j.changed}<Button tiny disabled={busy === j.id} onclick={() => void revert(j)}>되돌리기</Button>{/if}
        <JobMenu job={j} revert={false} onpick={(what) => act(j, what)} />
      </div>
      <div class="changes"><ChangesView job={j} /></div>
    </div>
  {:else}
    <div class="cap" class:top={claude.blocked}>{place === null ? '지난 요청' : '이 페이지의 지난 요청'}</div>
    <!-- 지난 요청이 길어도 쓰는 칸은 제자리에 있고 이 목록만 스크롤된다 -->
    <div class="list">
    {#if error}
      <p class="sub none">{error}</p>
    {:else if list && rows.length === 0}
      <p class="sub none">아직 요청이 없어요.</p>
    {:else}
      <div class="past" bind:this={past}>
        {#each rows as j (j.id)}
          <div class="row" data-job={j.id} in:rise={{ by: 6 }}>
            <div class="grow">
              <div class="title">{j.prompt}</div>
              <div class="sub note"><span class="say" class:danger={j.status === 'failed' || j.status === 'conflict'}>{note(j)}</span>{#if j.at}<span class="num when">{dateLabel(j.at)}</span>{/if}</div>
              {#if isActive(j)}<div class="bar"><Bar value={null} label="처리 중" /></div>{/if}
            </div>
            {#if isActive(j)}
              <Button tiny disabled={requests.stopping(j.id)} onclick={() => void requests.cancel(j.id)}>취소</Button>
            {:else}
              {#if j.status === 'done' || j.status === 'reverted'}
                <Button tiny data-changes={j.id} onclick={() => (shown = j)}>{j.changed ? '변경 보기' : '답변 보기'}</Button>
              {/if}
              <JobMenu job={j} revert={busy !== j.id} onpick={(what) => act(j, what)} />
            {/if}
          </div>
        {/each}
        {#if more}<div class="more"><Button variant="ghost" onclick={() => void load(place, list?.at(-1)?.id)}>더 보기</Button></div>{/if}
      </div>
    {/if}
    </div>
  {/if}
</div>

<style>
  /* 창의 높이 안에서 쓰는 칸은 그대로 두고 목록과 변경 내용만 스크롤한다 */
  .ask { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }
  .box, .cap, .head { flex-shrink: 0; }
  .list { flex: 1 1 auto; min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  .view { display: flex; flex: 1 1 auto; flex-direction: column; min-height: 0; padding-top: 18px; }
  .view.top { padding-top: 0; }
  .box { border: 1.5px solid var(--ink); border-radius: 12px; padding: 14px 16px; }
  .text { min-height: 52px; max-height: 30vh; overflow-y: auto; font-size: var(--fs-body); }
  .text :global(.line) { min-height: 52px; }
  .foot { display: flex; align-items: center; gap: 10px; }
  .small { padding: 3px 10px; font-size: var(--fs-small); min-width: 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 240px; }
  .follow { display: flex; align-items: center; gap: 8px; margin: -4px 0 8px; font-size: var(--fs-small); }
  .follow .grow { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cap { padding: 18px 0 8px; }
  .cap.top { padding-top: 0; }
  .row { display: flex; align-items: center; gap: 10px; min-height: 66px; padding: 10px 0; border-top: 1px solid var(--line); }
  .title { font-weight: 500; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; overflow-wrap: anywhere; }
  .note { display: flex; gap: 10px; font-size: var(--fs-small); }
  .say { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .when { flex-shrink: 0; }
  .bar { margin-top: 8px; }
  .none { padding: 18px 0 10px; border-top: 1px solid var(--line); }
  .more { display: flex; justify-content: center; border-top: 1px solid var(--line); padding-top: 8px; }
  .view { outline: none; }
  .changes { min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  .head { display: flex; align-items: center; gap: 10px; padding-bottom: 12px; }
  .changes { border-top: 1px solid var(--line); padding-top: 14px; }
</style>
