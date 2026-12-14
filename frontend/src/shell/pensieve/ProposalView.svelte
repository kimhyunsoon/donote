<script lang="ts">
  import { untrack } from 'svelte';
  import { dateLabel } from '../../lib/dates';
  import { fade } from '../../lib/motion';
  import { PROPOSAL_ACTION_LABEL, PROPOSAL_STATUS_LABEL, fieldLabel, fieldText } from '../../lib/pensieve';
  import { pensieve } from '../../stores/pensieve.svelte';
  import { href } from '../../stores/route.svelte';
  import { toast } from '../../stores/toast.svelte';
  import Button from '../../ui/Button.svelte';
  import Icon from '../../ui/Icon.svelte';

  let { id }: { id: string } = $props();

  $effect(() => {
    const at = id;
    untrack(() => void pensieve.openProposal(at));
    return () => pensieve.leaveProposal(at);
  });

  const p = $derived(pensieve.proposal?.id === id ? pensieve.proposal : null);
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

<section class="proposal">
  <a class="back sub" href={href({ name: 'proposals' })}><Icon name="caret-left" size={16} />제안</a>

  {#if p}
    <article in:fade>
      <h1 class="disp">{PROPOSAL_ACTION_LABEL[p.action]}: {heading}</h1>
      <p class="meta">
        <span class="st {p.status}">{PROPOSAL_STATUS_LABEL[p.status]}</span>
        {#if p.by}<span>{p.by}</span>{/if}
        <span class="sub num">{dateLabel(p.created_at)}</span>
        {#if p.decided_at}<span class="sub num">정한 때 {dateLabel(p.decided_at)}</span>{/if}
      </p>

      {#if p.reason}<p class="reason"><span class="sub">이유</span>{p.reason}</p>{/if}
      {#if p.status === 'rejected' && p.decided_note}<p class="banner warn">반려 사유: {p.decided_note}</p>{/if}
      {#if p.status === 'approved' && p.result_id}
        <p class="banner">반영됐어요. <a class="pageref" href={href({ name: 'memory', id: p.result_id })}>기억 보기</a></p>
      {:else if p.status === 'approved' && p.action === 'off'}
        <p class="banner">반영됐어요. 이 기억은 제안한 계정에서만 빠졌어요.</p>
      {/if}
      {#if p.moved}
        <p class="banner warn">제안한 뒤에 기억이 바뀌었어요. 아래 지금 글은 바뀐 뒤의 글이에요. 다시 견주어 보고 승인해 주세요.</p>
      {/if}

      {#if p.action === 'off'}
        <p class="lead">이 전체 기억을 제안한 계정에서만 끄자는 제안이에요. 다른 계정에는 그대로 보여요.</p>
        {#if p.entry}
          <div class="card">
            <a class="pageref" href={href({ name: 'memory', id: p.entry.id })}>{p.entry.title}</a>
            {#if p.entry.text}<p class="text">{p.entry.text}</p>{/if}
          </div>
        {/if}
      {:else}
        {#if p.entry}
          <p class="lead">대상: <a class="pageref" href={href({ name: 'memory', id: p.entry.id })}>{p.entry.title}</a></p>
        {/if}
        <div class="fields">
          {#each p.fields as f (f.key)}
            <section class="field">
              <h2 class="sub">{fieldLabel(f.key)}</h2>
              <div class="pair" class:one={p.action === 'create'}>
                {#if p.action !== 'create'}
                  <div class="side now"><span class="tag">지금</span><p class="text">{fieldText(f.key, f.now)}</p></div>
                {/if}
                <div class="side then"><span class="tag">제안</span><p class="text">{fieldText(f.key, f.proposed)}</p></div>
              </div>
            </section>
          {/each}
        </div>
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
            <Button variant="primary" disabled={busy} onclick={approve}>{p.moved ? '지금 글과 견주고 승인' : '승인'}</Button>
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
  .proposal { padding-top: 4px; }
  .back { display: inline-flex; align-items: center; gap: 4px; min-height: 36px; font-size: var(--fs-small); }
  h1 { margin-top: 12px; font-size: var(--fs-title); overflow-wrap: anywhere; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; margin-top: 10px; font-size: var(--fs-small); }
  .st { padding: 0 8px; border: 1px solid var(--line); border-radius: var(--rt); color: var(--sub); }
  .st.pending { border-color: currentColor; color: var(--acc); }
  .st.rejected { color: var(--danger); }
  .reason { display: flex; gap: 10px; margin-top: 14px; font-size: var(--fs-small); overflow-wrap: anywhere; }
  .banner { margin-top: 12px; padding: 10px 14px; border-radius: var(--r); background: var(--sel); font-size: var(--fs-small); }
  .banner.warn { color: var(--danger); }
  .lead { margin-top: 18px; font-size: var(--fs-small); }
  .pageref { border-bottom: 1px solid var(--line); overflow-wrap: anywhere; }
  .card { margin-top: 12px; padding: 12px 14px; border-radius: var(--r); background: var(--panel); }
  .fields { display: flex; flex-direction: column; gap: 18px; margin-top: 20px; }
  .field h2 { font-size: var(--fs-small); font-weight: 500; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-top: 6px; }
  .pair.one { grid-template-columns: 1fr; }
  .side { min-width: 0; padding: 10px 12px; border-radius: var(--r); background: var(--panel); }
  .side.then { box-shadow: inset 3px 0 0 var(--acc); }
  .tag { font-size: var(--fs-small); color: var(--sub); }
  .text { margin-top: 4px; white-space: pre-wrap; overflow-wrap: anywhere; font-size: var(--fs-small); }
  .reject { display: flex; flex-direction: column; gap: 8px; margin-top: 28px; }
  textarea { width: 100%; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--r2); background: var(--raise); color: var(--ink); font: inherit; font-size: 16px; resize: vertical; }
  textarea:focus { border-color: var(--focus); outline: none; }
  .acts { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 10px; margin-top: 28px; }
  .reject .acts { margin-top: 0; }
  .small { font-size: var(--fs-small); }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 16vh; color: var(--sub); text-align: center; }
  /* 좁은 폭에서는 지금 글과 제안 글을 위아래로 둔다 */
  @media (max-width: 640px) {
    .pair { grid-template-columns: 1fr; }
  }
  @media (hover: hover) {
    .back:hover { color: var(--ink); }
    .pageref:hover { border-color: var(--ink); }
  }
</style>
