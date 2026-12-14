<script lang="ts">
  import { onMount } from 'svelte';
  import { dateLabel } from '../../lib/dates';
  import { fade } from '../../lib/motion';
  import { KINDS, KIND_COLOR, KIND_LABEL, SETUP_ASK, STATUS_LABEL, areaLabel, kindLabel, type MemoryKind } from '../../lib/pensieve';
  import CopyField from '../CopyField.svelte';
  import { pensieve } from '../../stores/pensieve.svelte';
  import { href } from '../../stores/route.svelte';
  import Button from '../../ui/Button.svelte';
  import Icon from '../../ui/Icon.svelte';

  let { onsettings }: { onsettings: () => void } = $props();

  type Tab = MemoryKind | 'all' | 'retired';
  const TABS: { value: Tab; label: string }[] = [{ value: 'all', label: '전체' }, ...KINDS.map((k) => ({ value: k, label: KIND_LABEL[k] })), { value: 'retired', label: '보관' }];

  const tab = $derived<Tab>(pensieve.retired && !pensieve.due ? 'retired' : (pensieve.kind ?? 'all'));

  function count(t: Tab): number {
    if (t === 'all') return pensieve.total;
    if (t === 'retired') return pensieve.shelved;
    return pensieve.counts[t];
  }

  function pick(t: Tab): void {
    if (t === 'retired') pensieve.filter({ kind: null, retired: true, due: false });
    else pensieve.filter({ kind: t === 'all' ? null : t, retired: false });
  }

  onMount(() => void pensieve.load());

  /** 내린 것까지 아무 기억도 없다. 거르기 때문에 빈 것과 나눈다 */
  const empty = $derived(pensieve.known && pensieve.stored === 0);

  function oninput(e: Event & { currentTarget: HTMLInputElement }): void {
    if (e instanceof InputEvent && e.isComposing) return;
    pensieve.filter({ query: e.currentTarget.value });
  }
</script>

<section class="pensieve">
  <h1 class="disp"><Icon name="brain" size={28} />Pensieve</h1>
  <p class="sub lead">AI 가 쓰고 고치는 기억이에요.</p>

  {#if empty}
    <div class="note" in:fade>
      <p>AI 를 연결하면 여기에 기억이 쌓여요.</p>
      <p class="small">연결한 AI 에게 이 문장을 말하면 처음 설정을 도와줘요.</p>
      <div class="ask"><CopyField label="첫 문장" value={SETUP_ASK} /></div>
      <Button onclick={onsettings}>설정 열기</Button>
    </div>
  {:else}
    <label class="pill">
      <Icon name="magnifying-glass" size={16} />
      <input type="search" aria-label="기억 찾기" placeholder="기억 찾기" autocomplete="off" spellcheck="false" value={pensieve.query} {oninput} oncompositionend={(e) => pensieve.filter({ query: e.currentTarget.value })} />
    </label>

    <div class="tabs" role="tablist" aria-label="종류">
      {#each TABS as t (t.value)}
        <button type="button" role="tab" aria-selected={tab === t.value} class:on={tab === t.value} onclick={() => pick(t.value)}>{t.label}<span class="num count">{count(t.value)}</span></button>
      {/each}
    </div>

    <div class="row">
      {#if pensieve.due}
        <button type="button" class="chip" onclick={() => pensieve.filter({ due: false })}>기한 지난 것만<Icon name="x" size={14} /></button>
      {:else}
        <span class="sub">{#if pensieve.overdue > 0 && tab !== 'retired'}<button type="button" class="link-like" onclick={() => pensieve.filter({ due: true })}>기한 지남 {pensieve.overdue}</button>{/if}</span>
      {/if}
    </div>

    {#if pensieve.listState === 'error'}
      <div class="note" in:fade>
        <p>기억을 불러오지 못했어요.</p>
        <Button onclick={() => void pensieve.load()}>다시 시도</Button>
      </div>
    {:else if pensieve.listState === 'ready' && pensieve.list.length === 0}
      <p class="note" in:fade>조건에 맞는 기억이 없어요.</p>
    {:else}
      <ul class="list">
        {#each pensieve.list as m (m.id)}
          <li>
            <a href={href({ name: 'memory', id: m.id })} class:gone={m.status === 'retired' || m.status === 'superseded'}>
              <span class="title">{m.title}</span>
              <span class="meta">
                <span class="kind g{KIND_COLOR[m.kind as MemoryKind] ?? 1}">{kindLabel(m.kind, m.subtype)}</span>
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
  h1 { display: flex; align-items: center; gap: 10px; font-size: var(--fs-title); }
  .lead { margin-top: 6px; font-size: var(--fs-small); }
  .pill { display: flex; align-items: center; gap: 6px; height: 40px; margin-top: 20px; padding: 0 14px; border: 1px solid var(--line); border-radius: 999px; background: var(--raise); color: var(--sub); cursor: text; transition: border-color var(--t-fast) var(--ease), box-shadow var(--t-fast) var(--ease); }
  .pill:focus-within { border-color: var(--focus); box-shadow: 0 0 0 2px color-mix(in srgb, var(--focus) 25%, transparent); }
  .pill input { flex: 1; min-width: 0; height: 100%; padding: 0; border: 0; background: none; outline: none; color: var(--ink); font-size: 16px; }
  .tabs { display: flex; gap: 6px; margin: 14px calc(-1 * var(--gutter)) 0; padding: 2px var(--gutter); overflow-x: auto; scrollbar-width: none; }
  .tabs::-webkit-scrollbar { display: none; }
  .tabs button { display: inline-flex; align-items: center; gap: 6px; flex-shrink: 0; min-height: 34px; padding: 0 12px; border: 1px solid var(--line); border-radius: 999px; color: var(--sub); font-size: var(--fs-small); white-space: nowrap; transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .tabs button.on { border-color: var(--ink); background: var(--ink); color: var(--bg); }
  .count { opacity: 0.7; }
  .row { display: flex; align-items: center; gap: 10px; min-height: 44px; margin-top: 6px; }
  .small { font-size: var(--fs-small); }
  .link-like { min-height: 32px; color: var(--danger); font-size: var(--fs-small); font-weight: 500; }
  .chip { display: inline-flex; align-items: center; gap: 6px; min-height: 32px; padding: 0 10px; border-radius: 999px; background: var(--sel); font-size: var(--fs-small); }
  .list { margin: 4px 0 0; padding: 0; list-style: none; }
  .list a { display: flex; flex-direction: column; gap: 4px; padding: 12px 10px; margin: 0 -10px; border-radius: var(--r); transition: background-color var(--t-fast) var(--ease); }
  .list li + li a { border-top: 1px solid var(--line); border-radius: 0; }
  .title { font-weight: 500; overflow-wrap: anywhere; }
  .gone .title { color: var(--sub); text-decoration: line-through; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; font-size: var(--fs-small); }
  .kind { padding: 0 8px; border-radius: var(--rt); font-weight: 500; }
  .st { padding: 0 8px; border: 1px solid var(--line); border-radius: var(--rt); color: var(--sub); }
  .st.overdue { border-color: currentColor; color: var(--danger); }
  .when { margin-left: auto; }
  .snippet { font-size: var(--fs-small); overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .ask { width: min(360px, 100%); }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 12vh; color: var(--sub); text-align: center; }
  @media (hover: hover) {
    .list a:hover { background: var(--sel); }
    .tabs button:not(.on):hover { background: var(--sel); color: var(--ink); }
  }
</style>
