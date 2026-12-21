<script lang="ts">
  import { onMount } from 'svelte';
  import { dateLabel } from '../../lib/dates';
  import { fade } from '../../lib/motion';
  import { KINDS, KIND_COLOR, KIND_LABEL, PROPOSAL_STATUS_LABEL, SETUP_ASK, STATUS_LABEL, areaLabel, kindLabel, layerLabel, proposalLabel, type MemoryKind, type MemorySummary } from '../../lib/pensieve';
  import CopyField from '../CopyField.svelte';
  import { pensieve } from '../../stores/pensieve.svelte';
  import { href, router } from '../../stores/route.svelte';
  import Button from '../../ui/Button.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Segmented from '../../ui/Segmented.svelte';

  /** proposals 면 기억 대신 제안을 보인다 */
  let { onsettings, proposals = false }: { onsettings: () => void; proposals?: boolean } = $props();

  // 화면은 두 단이다. 맨 위에서 기억과 제안을 고르고, 기억 안에서 종류와 상태를 따로 거른다
  type View = 'memories' | 'proposals';
  const view = $derived<View>(proposals ? 'proposals' : 'memories');
  const views = $derived([
    { value: 'memories' as const, label: '기억' },
    { value: 'proposals' as const, label: pensieve.pending > 0 ? `제안 ${pensieve.pending}` : '제안' },
  ]);

  function pickView(v: View): void {
    router.go({ name: v === 'proposals' ? 'proposals' : 'pensieve' });
  }

  // 보관 탭에는 내린 것과 기한 지난 것을 함께 둔다. 기한 지난 것은 현재에서 뺀다
  type Tab = MemoryKind | 'all' | 'retired';
  const TABS: { value: Tab; label: string }[] = [{ value: 'all', label: '전체' }, ...KINDS.map((k) => ({ value: k, label: KIND_LABEL[k] })), { value: 'retired', label: '보관' }];
  const tab = $derived<Tab>(pensieve.retired ? 'retired' : (pensieve.kind ?? 'all'));

  function count(t: Tab): number {
    if (t === 'all') return pensieve.total;
    if (t === 'retired') return pensieve.shelved;
    return pensieve.counts[t];
  }

  function pick(t: Tab): void {
    if (t === 'retired') pensieve.filter({ kind: null, retired: true, due: false });
    else pensieve.filter({ kind: t === 'all' ? null : t, retired: false, due: false });
  }

  /** 제안 찾기. 제목과 요청한 계정으로 */
  let proposalQuery = $state('');
  const proposalsShown = $derived.by(() => {
    const q = proposalQuery.trim().toLowerCase();
    if (q === '') return pensieve.proposals;
    return pensieve.proposals.filter((p) => p.title.toLowerCase().includes(q) || (p.by ?? '').toLowerCase().includes(q));
  });

  onMount(() => {
    void pensieve.load();
    void pensieve.loadProposals();
  });

  /** 보관은 기한 지난 것, 내린 것 차례로 둔다 */
  const shown = $derived<MemorySummary[]>(tab === 'retired' ? [...pensieve.late, ...pensieve.list] : pensieve.list.filter((m) => m.status !== 'overdue' && m.status !== 'expired'));

  /** 내린 것까지 아무 기억도 없다. 거르기 때문에 빈 것과 나눈다 */
  const empty = $derived(pensieve.known && pensieve.layer === null && pensieve.stored === 0);

  function oninput(e: Event & { currentTarget: HTMLInputElement }): void {
    if (e instanceof InputEvent && e.isComposing) return;
    pensieve.filter({ query: e.currentTarget.value });
  }
</script>

<section class="pensieve">
  <div class="top">
    <div>
      <h1 class="disp"><Icon name="brain" size={28} />Pensieve</h1>
      <p class="sub lead">AI 가 쓰고 고치는 기억이에요.</p>
    </div>
    {#if !empty}<Segmented round label="보기" options={views} value={view} onchange={pickView} />{/if}
  </div>

  {#if empty}
    <div class="note" in:fade>
      <p>AI 를 연결하면 여기에 기억이 쌓여요.</p>
      <p class="small">연결한 AI 에게 이 문장을 말하면 처음 설정을 도와줘요.</p>
      <div class="ask"><CopyField label="첫 문장" value={SETUP_ASK} /></div>
      <Button onclick={onsettings}>설정 열기</Button>
    </div>
  {:else if view === 'proposals'}
    {#if pensieve.proposalsState === 'error'}
      <div class="note" in:fade>
        <p>제안을 불러오지 못했어요.</p>
        <Button onclick={() => void pensieve.loadProposals()}>다시 시도</Button>
      </div>
    {:else if pensieve.proposalsState === 'ready' && pensieve.proposals.length === 0}
      <p class="note" in:fade>{pensieve.owner ? '기다리는 제안이 없어요.' : '아직 올린 제안이 없어요.'}</p>
    {:else}
      <p class="sub small hint">{pensieve.owner ? '다른 계정의 AI 가 이 계정이 오너인 전체나 팀 기억에 올린 제안과 이 계정의 제안이에요. 승인해야 반영돼요.' : '이 계정의 AI 가 전체나 팀 기억에 올린 제안이에요. 오너 계정이 승인하면 반영돼요.'}</p>
      <label class="pill">
        <Icon name="magnifying-glass" size={16} />
        <input type="search" aria-label="제안 찾기" placeholder="제목이나 요청한 계정으로 찾기" autocomplete="off" spellcheck="false" bind:value={proposalQuery} />
      </label>
      {#if proposalsShown.length === 0}<p class="note" in:fade>조건에 맞는 제안이 없어요.</p>{/if}
      <ul class="list">
        {#each proposalsShown as p (p.id)}
          <li>
            <a href={href({ name: 'proposal', id: p.id })}>
              <span class="title">{p.title}</span>
              <span class="meta">
                <span class="st">{proposalLabel(p)}</span>
                {#if p.status !== 'pending'}<span class="st" class:no={p.status === 'rejected'}>{PROPOSAL_STATUS_LABEL[p.status]}</span>{/if}
                {#if p.by}<span class="sub">{p.by}</span>{/if}
                {#if p.status !== 'pending' && p.decided_by}<span class="sub">정한 계정 {p.decided_by}</span>{/if}
                <span class="sub num when">{dateLabel(p.created_at)}</span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
    {/if}
  {:else}
    <div class="tools">
      <label class="pill">
        <Icon name="magnifying-glass" size={16} />
        <input type="search" aria-label="기억 찾기" placeholder="기억 찾기" autocomplete="off" spellcheck="false" value={pensieve.query} {oninput} oncompositionend={(e) => pensieve.filter({ query: e.currentTarget.value })} />
      </label>
      <select aria-label="팀으로 거르기" value={pensieve.layer ?? ''} onchange={(e) => pensieve.filter({ layer: e.currentTarget.value || null })}>
        <option value="">모두 보기</option>
        {#each pensieve.teams as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        <option value="all">전체 기억</option>
        <option value="personal">개인 기억</option>
      </select>
    </div>

    <div class="tabs" role="tablist" aria-label="종류">
      {#each TABS as t (t.value)}
        <button type="button" role="tab" aria-selected={tab === t.value} class:on={tab === t.value} onclick={() => pick(t.value)}>{t.label}<span class="num count">{count(t.value)}</span></button>
      {/each}
    </div>

    {#if pensieve.listState === 'error'}
      <div class="note" in:fade>
        <p>기억을 불러오지 못했어요.</p>
        <Button onclick={() => void pensieve.load()}>다시 시도</Button>
      </div>
    {:else if pensieve.listState === 'ready' && shown.length === 0}
      <p class="note" in:fade>조건에 맞는 기억이 없어요.</p>
    {:else}
      <ul class="list">
        {#each shown as m (m.id)}
          <li>
            <a href={href({ name: 'memory', id: m.id })} class:gone={m.status === 'retired' || m.status === 'superseded'}>
              <span class="title">{m.title}</span>
              <span class="meta">
                <span class="kind g{KIND_COLOR[m.kind as MemoryKind] ?? 1}">{kindLabel(m.kind, m.subtype)}</span>
                {#if m.layer === 'all'}<span class="st all" title="모든 계정이 함께 읽는 기억">전체</span>
                {:else if layerLabel(m.layer, m.layer_name)}<span class="st all" title="팀 구성원이 함께 읽는 기억">{layerLabel(m.layer, m.layer_name)}</span>{/if}
                {#if m.status !== 'valid'}<span class="st {m.status}">{STATUS_LABEL[m.status]}</span>{/if}
                {#if m.basis === 'ai'}<span class="st" title="사용자가 확인하지 않은 AI 추론">AI 추론</span>{/if}
                {#if m.security}<span class="st sec">보안</span>{/if}
                <span class="sub">{m.areas.map(areaLabel).join(', ')}</span>
                <span class="sub num when">{dateLabel(m.updated_at)}</span>
              </span>
              {#if m.snippet}<span class="sub snippet">{m.snippet}</span>{/if}
            </a>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<style>
  .pensieve { padding-top: 12px; }
  .top { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 14px 20px; }
  h1 { display: flex; align-items: center; gap: 10px; font-size: var(--fs-title); }
  .lead { margin-top: 6px; font-size: var(--fs-small); }
  .pill { display: flex; align-items: center; gap: 6px; height: 40px; margin-top: 20px; padding: 0 14px; border: 1px solid var(--line); border-radius: 999px; background: var(--raise); color: var(--sub); cursor: text; transition: border-color var(--t-fast) var(--ease), box-shadow var(--t-fast) var(--ease); }
  .pill:focus-within { border-color: var(--focus); box-shadow: 0 0 0 2px color-mix(in srgb, var(--focus) 25%, transparent); }
  .pill input { flex: 1; min-width: 0; height: 100%; padding: 0; border: 0; background: none; outline: none; color: var(--ink); font-size: 16px; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; margin-top: 20px; }
  .tools .pill { flex: 1 1 220px; min-width: 0; margin-top: 0; }
  select { min-height: max(32px, calc(var(--tap) - 8px)); max-width: 180px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); font: inherit; font-size: var(--fs-small); }
  .tabs { display: flex; gap: 6px; margin: 14px calc(-1 * var(--gutter)) 0; padding: 2px var(--gutter); overflow-x: auto; scrollbar-width: none; }
  .tabs::-webkit-scrollbar { display: none; }
  .tabs button { display: inline-flex; align-items: center; gap: 6px; flex-shrink: 0; min-height: 34px; padding: 0 12px; border: 1px solid var(--line); border-radius: 999px; color: var(--sub); font-size: var(--fs-small); white-space: nowrap; transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .tabs button.on { border-color: var(--ink); background: var(--ink); color: var(--bg); }
  .count { opacity: 0.7; }
  .small { font-size: var(--fs-small); }
  .list { margin: 10px 0 0; padding: 0; list-style: none; }
  .list a { display: flex; flex-direction: column; gap: 4px; padding: 12px 10px; margin: 0 -10px; border-radius: var(--r); transition: background-color var(--t-fast) var(--ease); }
  .list li + li a { border-top: 1px solid var(--line); border-radius: 0; }
  .title { font-weight: 500; overflow-wrap: anywhere; }
  .gone .title { color: var(--sub); }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; font-size: var(--fs-small); }
  .kind { padding: 0 8px; border-radius: var(--rt); font-weight: 500; }
  .st { padding: 0 8px; border: 1px solid var(--line); border-radius: var(--rt); color: var(--sub); }
  .st.overdue, .st.expired, .st.no { border-color: currentColor; color: var(--danger); }
  .st.all { border-color: var(--acc); color: var(--acc); }
  .hint { margin-top: 12px; }
  .when { margin-left: auto; }
  .snippet { font-size: var(--fs-small); overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .ask { width: min(360px, 100%); }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 12vh; color: var(--sub); text-align: center; }
  @media (hover: hover) {
      .list a:hover { background: var(--sel); }
    .tabs button:not(.on):hover { background: var(--sel); color: var(--ink); }
  }
</style>
