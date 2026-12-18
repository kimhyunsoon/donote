<script lang="ts">
  import { untrack } from 'svelte';
  import { dateLabel } from '../../lib/dates';
  import { fade } from '../../lib/motion';
  import { PROPOSAL_STATUS_LABEL, fieldLabel, proposalLabel, scopeText } from '../../lib/pensieve';
  import { pensieve } from '../../stores/pensieve.svelte';
  import { href, router } from '../../stores/route.svelte';
  import { toast } from '../../stores/toast.svelte';
  import Button from '../../ui/Button.svelte';
  import Icon from '../../ui/Icon.svelte';
  import MemorySheet from './MemorySheet.svelte';

  let { id }: { id: string } = $props();

  $effect(() => {
    const at = id;
    untrack(() => void pensieve.openProposal(at));
    return () => pensieve.leaveProposal(at);
  });

  const p = $derived(pensieve.proposal?.id === id ? pensieve.proposal : null);
  const heading = $derived(p?.after?.title ?? p?.current?.title ?? p?.entry?.title ?? '제목 없음');
  /** 승인하면 범위가 지금과 달라진다 */
  const everyone = $derived(!p?.current_scope || p.current_scope.layer === 'all' ? '모든 계정' : `${p.current_scope.layer_name ?? p.current_scope.layer} 팀의 모든 계정`);
  const scopeMoves = $derived(!!p?.current_scope && !!p.after_scope && scopeText(p.current_scope) !== scopeText(p.after_scope));

  /** 반려 사유의 글자 수 상한. 서버의 이유 칸과 같다 */
  const REASON_MAX = 1000;

  /** 반려 사유를 쓰는 중 */
  let rejecting = $state(false);
  let note = $state('');
  let busy = $state(false);

  const FAIL: Record<string, string> = {
    changed: '그사이 기억이 바뀌었어요. 다시 견주어 보세요.',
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

  /** 지금 기억에 얹어 승인한다. 화면의 '지금'이 곧 서버의 지금 rev 다 */
  function approve(): void {
    void run('approve', p?.now_rev !== null && p?.now_rev !== undefined ? { rev: p.now_rev } : {});
  }

  function reject(): void {
    void run('reject', note.trim() === '' ? {} : { note: note.trim() });
  }
</script>

<section class="proposal">
  <a class="back sub" href={href({ name: 'proposals' })}><Icon name="caret-left" size={16} />제안</a>

  {#if p}
    <article in:fade>
      <p class="chips">
        <span class="chip">{proposalLabel(p)}</span>
        {#if p.status !== 'pending'}<span class="chip" class:no={p.status === 'rejected'}>{PROPOSAL_STATUS_LABEL[p.status]}</span>{/if}
      </p>
      <h1 class="disp">{heading}</h1>

      {#if p.status === 'approved' && p.result_id}
        <p class="banner">반영됐어요. <a class="pageref" href={href({ name: 'memory', id: p.result_id })}>기억 보기</a></p>
      {:else if p.status === 'approved' && p.action === 'off'}
        <p class="banner">반영됐어요. 이 기억은 요청한 계정에서만 빠졌어요.</p>
      {:else if p.status === 'withdrawn'}
        <p class="banner">요청한 계정이 거둔 제안이에요.</p>
      {/if}
      {#if (p.action === 'retire' || p.action === 'extend') && p.status !== 'approved' && p.current?.status !== 'valid' && p.current?.status !== 'overdue' && p.current?.status !== 'expired'}
        <p class="banner">대상 기억이 이미 내려졌어요. 반려해 주세요.</p>
      {:else if p.can_approve && (p.action === 'create' || p.action === 'update') && !p.after}
        <p class="banner warn">지금은 이 제안을 반영할 수 없어요. 대상 기억이 보관됐거나 내용이 맞지 않아요.</p>
      {/if}

      <dl class="facts">
        {#if p.by}<dt>요청한 계정</dt><dd>{p.by}</dd>{/if}
        <dt>올린 일시</dt><dd class="num">{dateLabel(p.created_at)}</dd>
        {#if p.decided_at}<dt>정한 일시</dt><dd class="num">{dateLabel(p.decided_at)}</dd>{/if}
        {#if p.decided_by}<dt>정한 계정</dt><dd>{p.decided_by}</dd>{/if}
        {#if p.status === 'rejected' && p.decided_note}<dt>반려 사유</dt><dd class="wrap">{p.decided_note}</dd>{/if}
        {#if p.reason}<dt>이유</dt><dd class="wrap">{p.reason}</dd>{/if}
        {#if p.action === 'extend'}<dt>요청한 기한</dt><dd class="num">{p.review_due ? dateLabel(p.review_due) : '승인한 날부터 기본 기간'}</dd>{/if}
        {#if p.action === 'update' && p.fields.length > 0}<dt>바뀌는 칸</dt><dd>{p.fields.map((f) => fieldLabel(f.key)).join(', ')}</dd>{/if}
      </dl>

      <h2 class="disp">적용 범위</h2>
      {#if p.action === 'retire'}
        <p class="scope">승인하면 {everyone}에서 내려져요. AI 가 근거로 쓰지 않아요.</p>
      {:else if p.action === 'extend'}
        <p class="scope">승인하면 {everyone}에 검토 기한이 늘어나요.</p>
      {:else if p.action === 'off'}
        <p class="scope">{p.by ?? '요청한'} 계정에서만 빠져요. 다른 계정에는 그대로 보여요.</p>
      {:else if p.after_scope}
        <p class="scope">{scopeText(p.after_scope)}</p>
        {#if p.promote}<p class="scope">승격이에요. 승인하면 {p.by ?? '요청한'} 계정의 원본 기억은 내려지고 이 기억으로 옮겨져요.</p>{/if}
        {#if scopeMoves && p.current_scope}<p class="sub small">지금은 {scopeText(p.current_scope)}</p>{/if}
      {:else if p.current_scope}
        <p class="scope">{scopeText(p.current_scope)}</p>
      {/if}

      {#snippet card(label: string, m: NonNullable<typeof p.current>, after: boolean)}
        <section class="card" class:after>
          <span class="chip tag">{label}</span>
          <MemorySheet {m} />
        </section>
      {/snippet}

      {#if p.action === 'create'}
        {#if p.after}<div class="cards">{@render card('승인하면 생길 규칙', p.after, true)}</div>{/if}
        {#if p.similar.length > 0}
          <h2 class="disp">비슷한 기억</h2>
          <p class="sub small">같은 뜻이면 새로 만들기보다 이 기억을 고치는 편이 나아요.</p>
          <ul class="near">
            {#each p.similar as m (m.id)}
              <li><a class="pageref" href={href({ name: 'memory', id: m.id })}>{m.title}</a></li>
            {/each}
          </ul>
        {/if}
      {:else if p.action === 'retire' || p.action === 'extend' || p.action === 'off'}
        {#if p.current}<div class="cards">{@render card(p.action === 'retire' ? '내릴 규칙' : p.action === 'extend' ? '기한을 늘릴 규칙' : '끌 규칙', p.current, false)}</div>{/if}
      {:else if p.after && p.current}
        <div class="cards compare">
          {@render card('지금 규칙', p.current, false)}
          {@render card('승인하면', p.after, true)}
        </div>
      {:else if p.current}
        <div class="cards">{@render card('지금 규칙', p.current, false)}</div>
      {/if}

      {#if rejecting}
        <div class="reject" in:fade>
          <label class="sub small" for="reject-note">반려 사유</label>
          <textarea id="reject-note" rows="3" maxlength={REASON_MAX} bind:value={note} placeholder="요청한 계정에 알림으로 가요."></textarea>
          <div class="acts">
            <Button variant="ghost" onclick={() => (rejecting = false)}>취소</Button>
            <Button variant="danger" disabled={busy} onclick={reject}>반려</Button>
          </div>
        </div>
      {:else if p.can_approve || p.can_reject || p.can_withdraw}
        <div class="acts">
          {#if p.can_withdraw}<Button disabled={busy} onclick={() => void run('withdraw')}>제안 거두기</Button>{/if}
          {#if p.can_reject}<Button onclick={() => (rejecting = true)}>반려</Button>{/if}
          {#if p.can_approve}<Button variant="primary" disabled={busy || ((p.action === 'create' || p.action === 'update') && !p.after)} onclick={approve}>{p.status === 'rejected' ? '다시 승인' : '승인'}</Button>{/if}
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
  .proposal { padding-top: 4px; }
  .back { display: inline-flex; align-items: center; gap: 4px; min-height: 36px; font-size: var(--fs-small); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 12px; font-size: var(--fs-small); }
  .chip { padding: 0 10px; border: 1px solid var(--line); border-radius: var(--rt); color: var(--sub); }
  .chip.no { border-color: currentColor; color: var(--danger); }
  h1 { margin-top: 8px; font-size: var(--fs-title); overflow-wrap: anywhere; }
  h2 { display: flex; align-items: center; gap: 8px; margin-top: 36px; font-size: var(--fs-h3, 1.1rem); }
  .banner { margin-top: 12px; padding: 10px 14px; border-radius: var(--r); background: var(--sel); font-size: var(--fs-small); }
  .banner.warn { color: var(--danger); }
  .facts { display: grid; grid-template-columns: max-content 1fr; gap: 6px 16px; margin: 18px 0 20px; font-size: var(--fs-small); }
  .facts dt { color: var(--sub); }
  .facts dd { margin: 0; min-width: 0; }
  .wrap { overflow-wrap: anywhere; white-space: pre-wrap; }
  .scope { margin-top: 10px; }
  .near { display: grid; gap: 8px; margin: 12px 0 0; padding-left: 18px; }
  .small { font-size: var(--fs-small); }
  .small:not(label) { margin-top: 6px; }
  .cards { display: grid; gap: 16px; margin-top: 32px; }
  .compare { grid-template-columns: 1fr 1fr; }
  .card { min-width: 0; padding: 16px 20px 20px; border: 1px solid var(--line); border-radius: var(--r2); }
  /* 승인하면 될 것이 눈에 먼저 들어온다 */
  .card.after { border-color: color-mix(in srgb, var(--ink) 45%, var(--line)); background: var(--raise); box-shadow: 0 2px 12px color-mix(in srgb, var(--ink) 10%, transparent); }
  .tag { display: inline-block; margin-bottom: 12px; font-size: var(--fs-small); font-weight: 600; }
  .card.after .tag { border-color: var(--ink); background: var(--ink); color: var(--bg); }
  .pageref { border-bottom: 1px solid var(--line); overflow-wrap: anywhere; }
  .reject { display: flex; flex-direction: column; gap: 8px; margin-top: 36px; }
  textarea { width: 100%; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--r2); background: var(--raise); color: var(--ink); font: inherit; font-size: 16px; resize: vertical; }
  textarea:focus { border-color: var(--focus); outline: none; }
  .acts { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 10px; margin-top: 36px; }
  .reject .acts { margin-top: 0; }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 16vh; color: var(--sub); text-align: center; }
  /* 좁은 폭에서는 지금과 승인한 뒤를 위아래로 둔다 */
  @media (max-width: 760px) {
    .compare { grid-template-columns: 1fr; }
  }
  @media (hover: hover) {
    .back:hover { color: var(--ink); }
    .pageref:hover { border-color: var(--ink); }
  }
</style>
