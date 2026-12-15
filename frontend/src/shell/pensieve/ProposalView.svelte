<script lang="ts">
  import { untrack } from 'svelte';
  import { dateLabel } from '../../lib/dates';
  import { fade } from '../../lib/motion';
  import type { Block } from '../../lib/page';
  import { PROPOSAL_ACTION_LABEL, PROPOSAL_STATUS_COLOR, PROPOSAL_STATUS_LABEL, fieldLabel, fieldText, type ProposalField } from '../../lib/pensieve';
  import { pensieve } from '../../stores/pensieve.svelte';
  import { href, router } from '../../stores/route.svelte';
  import { toast } from '../../stores/toast.svelte';
  import Button from '../../ui/Button.svelte';
  import Icon from '../../ui/Icon.svelte';
  import MemoryBody from './MemoryBody.svelte';

  let { id }: { id: string } = $props();

  $effect(() => {
    const at = id;
    untrack(() => void pensieve.openProposal(at));
    return () => pensieve.leaveProposal(at);
  });

  const p = $derived(pensieve.proposal?.id === id ? pensieve.proposal : null);

  /** 여러 줄로 보이는 칸. 나머지는 사실 표의 한 줄이다 */
  const LONG = new Set(['body', 'sources', 'links', 'props']);
  const short = $derived((p?.fields ?? []).filter((f) => !LONG.has(f.key)));
  const field = (key: string): ProposalField | undefined => p?.fields.find((f) => f.key === key);
  const blocks = (v: unknown): Block[] => (Array.isArray(v) ? (v as Block[]) : []);
  const lines = (key: string, v: unknown): string[] => (v === null || v === undefined ? [] : fieldText(key, v).split('\n'));

  const heading = $derived.by(() => {
    const title = p?.entry?.title ?? p?.fields.find((f) => f.key === 'title')?.proposed;
    return typeof title === 'string' && title !== '' ? title : '제목 없음';
  });

  /** 반려 사유의 글자 수 상한. 서버의 이유 칸과 같다 */
  const REASON_MAX = 1000;

  /** 반려 사유를 쓰는 중 */
  let rejecting = $state(false);
  let note = $state('');
  let busy = $state(false);

  const FAIL: Record<string, string> = {
    changed: '제안한 뒤에 기억이 바뀌었어요. 지금 글과 다시 견주어 보세요.',
    conflict: '이미 정해졌거나 정할 수 없는 제안이에요.',
  };

  async function run(what: 'approve' | 'reject' | 'withdraw', body: Record<string, unknown> = {}): Promise<void> {
    if (busy) return;
    busy = true;
    const fail = await pensieve.decide(id, what, body);
    busy = false;
    if (fail) {
      toast.show(FAIL[fail] ?? '처리하지 못했어요. 잠시 뒤 다시 시도해 주세요.');
      return;
    }
    rejecting = false;
    note = '';
    toast.show(what === 'approve' ? '승인했어요.' : what === 'reject' ? '반려했어요.' : '제안을 거뒀어요.');
    // 승인한 뒤에는 남은 제안을 이어서 본다
    if (what === 'approve') router.go({ name: 'proposals' });
  }

  /** 제안한 뒤 바뀌었으면 지금 rev 로 승인한다(지금 글과 견준 뒤) */
  function approve(): void {
    void run('approve', p?.moved && p.now_rev !== null ? { rev: p.now_rev } : {});
  }

  function reject(): void {
    if (note.trim() === '') return;
    void run('reject', { note: note.trim() });
  }
</script>

<section class="memory">
  <a class="back sub" href={href({ name: 'proposals' })}><Icon name="caret-left" size={16} />제안</a>

  {#if p}
    {@const create = p.action === 'create'}
    <article in:fade>
      <p class="chips">
        <span class="chip g7">{PROPOSAL_ACTION_LABEL[p.action]} 제안</span>
        <span class="chip g{PROPOSAL_STATUS_COLOR[p.status]}">{PROPOSAL_STATUS_LABEL[p.status]}</span>
      </p>
      <h1 class="disp">{heading}</h1>

      {#if p.status === 'rejected'}
        <p class="banner warn">반려됐어요.{#if p.decided_note} 사유: {p.decided_note}{/if}</p>
      {:else if p.status === 'approved' && p.result_id}
        <p class="banner">반영됐어요. <a class="pageref" href={href({ name: 'memory', id: p.result_id })}>기억 보기</a></p>
      {:else if p.status === 'approved' && p.action === 'off'}
        <p class="banner">반영됐어요. 이 기억은 제안한 계정에서만 빠졌어요.</p>
      {:else if p.status === 'withdrawn'}
        <p class="banner">제안한 계정이 거둔 제안이에요.</p>
      {/if}
      {#if p.moved}
        <p class="banner warn">제안한 뒤에 기억이 바뀌었어요. 아래 '지금'은 바뀐 뒤의 내용이에요. 다시 견주어 보고 승인해 주세요.</p>
      {/if}

      <dl class="facts">
        {#if p.by}<dt>제안한 계정</dt><dd>{p.by}</dd>{/if}
        <dt>올린 일시</dt><dd class="num">{dateLabel(p.created_at)}</dd>
        {#if p.decided_at}<dt>정한 일시</dt><dd class="num">{dateLabel(p.decided_at)}</dd>{/if}
        {#if p.entry}<dt>대상</dt><dd><a class="pageref" href={href({ name: 'memory', id: p.entry.id })}>{p.entry.title}</a></dd>{/if}
        {#if p.reason}<dt>이유</dt><dd class="wrap">{p.reason}</dd>{/if}
      </dl>

      {#if p.action === 'off'}
        <h2 class="disp">끌 기억</h2>
        <p class="sub small">제안한 계정에서만 빠지고 다른 계정에는 그대로 보여요.</p>
        {#if p.entry?.text}<p class="text">{p.entry.text}</p>{/if}
      {:else}
        {#if short.length > 0}
          {#if !create}<h2 class="disp">바뀌는 내용</h2>{/if}
          <dl class="facts">
            {#each short as f (f.key)}
              <dt>{fieldLabel(f.key)}</dt>
              <dd class="wrap">
                {#if !create}<span class="was">{fieldText(f.key, f.now)}</span><Icon name="caret-right" size={14} />{/if}{fieldText(f.key, f.proposed)}
              </dd>
            {/each}
          </dl>
        {/if}

        {#if field('body')}
          {@const b = field('body')}
          {#if create}
            {#if blocks(b?.proposed).length > 0}<MemoryBody blocks={blocks(b?.proposed)} />{/if}
          {:else}
            <h2 class="disp">본문</h2>
            <h3 class="sub group">제안</h3>
            {#if blocks(b?.proposed).length > 0}<MemoryBody blocks={blocks(b?.proposed)} />{:else}<p class="sub small">본문 없음</p>{/if}
            <h3 class="sub group">지금</h3>
            <div class="was-body">{#if blocks(b?.now).length > 0}<MemoryBody blocks={blocks(b?.now)} />{:else}<p class="sub small">본문 없음</p>{/if}</div>
          {/if}
        {/if}

        {#each ['props', 'sources', 'links'] as key (key)}
          {@const f = field(key)}
          {#if f}
            <h2 class="disp">{fieldLabel(key)}</h2>
            {#if !create}<h3 class="sub group">제안</h3>{/if}
            <ul class="plain">{#each lines(key, f.proposed) as l, i (i)}<li class="wrap">{l}</li>{/each}</ul>
            {#if !create}
              <h3 class="sub group">지금</h3>
              {#if lines(key, f.now).length > 0}
                <ul class="plain was-list">{#each lines(key, f.now) as l, i (i)}<li class="wrap">{l}</li>{/each}</ul>
              {:else}<p class="sub small">없음</p>{/if}
            {/if}
          {/if}
        {/each}
      {/if}

      {#if p.can_decide}
        {#if rejecting}
          <div class="reject" in:fade>
            <label class="sub small" for="reject-note">반려 사유</label>
            <textarea id="reject-note" rows="3" maxlength={REASON_MAX} bind:value={note} placeholder="제안한 계정에 알림으로 가요"></textarea>
            <div class="acts">
              <Button variant="ghost" onclick={() => (rejecting = false)}>취소</Button>
              <Button variant="danger" disabled={busy || note.trim() === ''} onclick={reject}>반려</Button>
            </div>
          </div>
        {:else}
          <div class="acts">
            <Button onclick={() => (rejecting = true)}>반려</Button>
            <Button variant="primary" disabled={busy} onclick={approve}>{p.moved ? '지금 내용과 견주고 승인' : '승인'}</Button>
          </div>
        {/if}
      {:else if p.can_withdraw}
        <div class="acts">
          <Button disabled={busy} onclick={() => void run('withdraw')}>제안 거두기</Button>
        </div>
      {/if}
    </article>
  {:else if pensieve.proposalState === 'missing'}
    <p class="note" in:fade>제안을 찾을 수 없어요.</p>
  {:else if pensieve.proposalState === 'error'}
    <div class="note" in:fade>
      <p>제안을 불러오지 못했어요.</p>
      <Button onclick={() => void pensieve.openProposal(id)}>다시 시도</Button>
    </div>
  {/if}
</section>

<style>
  /* 기억 하나 보기(MemoryView)와 같은 짜임이다 */
  .memory { padding-top: 4px; }
  .back { display: inline-flex; align-items: center; gap: 4px; min-height: 36px; font-size: var(--fs-small); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 12px; font-size: var(--fs-small); }
  .chip { padding: 0 10px; border-radius: var(--rt); font-weight: 500; }
  h1 { margin-top: 8px; font-size: var(--fs-title); overflow-wrap: anywhere; }
  h2 { display: flex; align-items: center; gap: 8px; margin-top: 36px; font-size: var(--fs-h3, 1.1rem); }
  .group { margin-top: 14px; font-size: var(--fs-small); font-weight: 500; }
  .banner { margin-top: 12px; padding: 10px 14px; border-radius: var(--r); background: var(--sel); font-size: var(--fs-small); }
  .banner.warn { color: var(--danger); }
  .facts { display: grid; grid-template-columns: max-content 1fr; gap: 6px 16px; margin: 18px 0 20px; font-size: var(--fs-small); }
  .facts dt { color: var(--sub); }
  .facts dd { margin: 0; min-width: 0; }
  .facts dd :global(.ic) { margin: 0 6px; vertical-align: -2px; color: var(--sub); }
  .wrap { overflow-wrap: anywhere; white-space: pre-wrap; }
  .was { color: var(--sub); text-decoration: line-through; }
  .was-body, .was-list { color: var(--sub); }
  .plain { display: flex; flex-direction: column; gap: 8px; margin: 10px 0 0; padding: 0; list-style: none; }
  .small { font-size: var(--fs-small); }
  .text { margin-top: 10px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .pageref { border-bottom: 1px solid var(--line); overflow-wrap: anywhere; }
  .reject { display: flex; flex-direction: column; gap: 8px; margin-top: 36px; }
  textarea { width: 100%; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--r2); background: var(--raise); color: var(--ink); font: inherit; font-size: 16px; resize: vertical; }
  textarea:focus { border-color: var(--focus); outline: none; }
  .acts { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 10px; margin-top: 36px; }
  .reject .acts { margin-top: 0; }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 16vh; color: var(--sub); text-align: center; }
  @media (hover: hover) {
    .back:hover { color: var(--ink); }
    .pageref:hover { border-color: var(--ink); }
  }
</style>
