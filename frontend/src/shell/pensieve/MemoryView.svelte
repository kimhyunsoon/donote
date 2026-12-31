<script lang="ts">
  import { untrack } from 'svelte';
  import { copyText } from '../../lib/code.svelte';
  import { dateLabel } from '../../lib/dates';
  import { fade } from '../../lib/motion';
  import { titleOf } from '../../lib/page';
  import { KIND_COLOR, SNAPSHOT_ACTIONS, STATUS_LABEL, actionLabel, areaLabel, company, kindLabel, layerLabel, relLabel, sourceLabel, subtypeLabel, type MemoryKind, type MemoryLink, type Source } from '../../lib/pensieve';
  import { confirm } from '../../stores/confirm.svelte';
  import { library } from '../../stores/library.svelte';
  import { pensieve } from '../../stores/pensieve.svelte';
  import { href, router } from '../../stores/route.svelte';
  import { toast } from '../../stores/toast.svelte';
  import Button from '../../ui/Button.svelte';
  import Icon from '../../ui/Icon.svelte';
  import LayerTag from './LayerTag.svelte';
  import MemoryBody from './MemoryBody.svelte';

  let { id }: { id: string } = $props();

  $effect(() => {
    const at = id;
    untrack(() => void pensieve.open(at));
    return () => pensieve.leave(at);
  });

  const m = $derived(pensieve.entry?.id === id ? pensieve.entry : null);

  /** 관계 이름과 방향별로 묶는다. 처음 나온 차례대로 */
  const groups = $derived.by(() => {
    const out: { label: string; items: MemoryLink[] }[] = [];
    const at = new Map<string, number>();
    for (const l of m?.links ?? []) {
      const label = relLabel(l.rel, l.dir);
      let i = at.get(label);
      if (i === undefined) {
        i = out.push({ label, items: [] }) - 1;
        at.set(label, i);
      }
      out[i]?.items.push(l);
    }
    return out;
  });

  const fields = $derived(Object.entries(m?.props ?? {}));

  /** 펼친 이력 줄의 rev. 내용을 볼 수 있는 이력만 */
  const shown = $derived(pensieve.history.find((h) => SNAPSHOT_ACTIONS.has(h.action) && String(h.rev) === router.query.rev)?.rev ?? null);

  // 기억을 다시 읽으면 그때의 내용이 비므로 함께 다시 읽는다
  $effect(() => {
    const rev = shown;
    if (m && rev !== null) untrack(() => void pensieve.snapshot(m.id, rev));
  });

  function toggle(rev: number): void {
    router.set({ rev: shown === rev ? null : String(rev) }, true);
  }

  function pageTitle(pid: string): string {
    const node = library.trail(pid).at(-1);
    return node?.id === pid ? titleOf(node) : '없는 페이지';
  }

  /** AI 에게 건네면 pensieve_get 으로 바로 찾을 수 있는 꼴 */
  async function copyRef(): Promise<void> {
    if (!m) return;
    const done = await copyText(`Pensieve 기억 ${m.id}: ${m.title}`);
    toast.show(done ? '기억 id 와 제목을 복사했어요.' : '복사하지 못했어요.');
  }

  /** 이 계정의 유효한 기억만 화면에서 보관한다 */
  const archivable = $derived(!!m?.mine && (m.status === 'valid' || m.status === 'overdue' || m.status === 'expired'));
  let archiving = $state(false);

  async function archive(): Promise<void> {
    if (!m) return;
    const detail = '보관한 기억은 AI 가 근거로 쓰지 않아요. 목록의 보관에서 다시 볼 수 있어요.';
    if (!(await confirm.ask({ title: '이 기억을 보관할까요?', detail, action: '보관', danger: true }))) return;
    archiving = true;
    try {
      const fail = await pensieve.retire(m.id);
      toast.show(fail === null ? '보관했어요.' : '보관하지 못했어요. 다시 시도해 주세요.');
    } finally {
      archiving = false;
    }
  }

  const web = (s: Source): boolean => !!s.ref && /^https?:\/\//.test(s.ref);
  const valueText = (v: unknown): string => (typeof v === 'string' ? v : JSON.stringify(v));
</script>

<section class="memory">
  <div class="top">
    <a class="back sub" href={router.seen({ name: 'pensieve' })}><Icon name="caret-left" size={16} />Pensieve</a>
    {#if m}
      <div class="acts">
        {#if archivable}<Button variant="ghost" small disabled={archiving} onclick={() => void archive()}>보관</Button>{/if}
        <Button variant="ghost" small icon="copy" aria-label="기억 id 와 제목 복사" onclick={() => void copyRef()}>복사</Button>
      </div>
    {/if}
  </div>

  {#if m}
    <article in:fade>
      <h1 class="disp" class:gone={m.status === 'retired' || m.status === 'superseded'}>{m.title}</h1>

      {#if m.status === 'superseded' && m.superseded_by}
        <p class="banner">새 기억으로 대체됐어요. <a class="pageref" href={href({ name: 'memory', id: m.superseded_by })}>새 기억 보기</a></p>
      {:else if m.status === 'retired'}
        <p class="banner">보관된 기억이에요. 근거로 쓰지 않아요.</p>
      {:else if m.status === 'overdue'}
        <p class="banner warn">검토 기한이 지났어요. AI 가 근거로 쓸 때 확인해 기한을 늘리거나 고쳐요.</p>
      {:else if m.status === 'expired'}
        <p class="banner warn">검토 기한이 지나 만료됐어요. AI 가 처음에 읽지 않고, 확인해 기한을 늘리면 다시 쓰여요.</p>
      {/if}
      {#if m.layer === 'all' && !m.mine}
        <p class="banner">모든 계정이 함께 읽는 {company()} 기억이에요. 바꾸거나 내리려면 AI 가 제안을 올리고 오너 계정이 승인해야 해요.</p>
      {:else if m.layer !== 'all' && layerLabel(m.layer, m.layer_name) && !m.mine}
        <p class="banner">팀 구성원이 함께 읽는 팀 기억이에요. 바꾸거나 내리려면 AI 가 제안을 올리고 그 팀의 오너 계정이 승인해야 해요.</p>
      {/if}

      <dl class="facts">
        <dt>계층</dt><dd><LayerTag layer={m.layer} name={m.layer_name} /></dd>
        <dt>종류</dt><dd><span class="kind g{KIND_COLOR[m.kind as MemoryKind] ?? 1}">{kindLabel(m.kind)}</span></dd>
        {#if m.subtype}<dt>구분</dt><dd>{subtypeLabel(m.subtype)}</dd>{/if}
        <dt>영역</dt><dd>{m.areas.map(areaLabel).join(', ')}</dd>
        {#if m.keys.length > 0}<dt>찾기 낱말</dt><dd class="tags">{#each m.keys as t (t)}<span class="tag">#{t}</span>{/each}</dd>{/if}
        <dt>상태</dt><dd class:warn={m.status === 'overdue' || m.status === 'expired'}>{STATUS_LABEL[m.status]}</dd>
        <dt>검토 기한</dt><dd class="num">{dateLabel(m.review_due)}</dd>
        <dt>근거</dt><dd>{m.basis === 'ai' ? 'AI 추론(사용자가 확인하지 않음)' : '사용자가 말하거나 확인함'}</dd>
        {#if m.security}<dt>보안</dt><dd>해당</dd>{/if}
        <dt>수정 일시</dt><dd class="num">{dateLabel(m.updated_at)}<span class="sub"> (버전 {m.rev})</span></dd>
      </dl>

      {#if m.body.length > 0}
        <MemoryBody blocks={m.body} />
      {/if}

      {#if fields.length > 0}
        <h2 class="disp">속성</h2>
        <dl class="facts">
          {#each fields as [k, v] (k)}<dt class="code">{k}</dt><dd class="wrap">{valueText(v)}</dd>{/each}
        </dl>
      {/if}

      <h2 class="disp">출처</h2>
      <ul class="plain">
        {#each m.sources as s, i (i)}
          <li>
            <span class="src">{sourceLabel(s.kind)}</span>
            {#if s.ref}
              {#if s.kind === 'page'}<a class="pageref" href={href({ name: 'page', id: s.ref })}>{pageTitle(s.ref)}</a>
              {:else if web(s)}<a class="pageref wrap" href={s.ref} target="_blank" rel="noopener noreferrer">{s.ref}</a>
              {:else}<span class="wrap">{s.ref}</span>{/if}
            {/if}
            {#if s.note}<span class="sub wrap">{s.note}</span>{/if}
            <span class="sub num">{dateLabel(s.at)}</span>
          </li>
        {/each}
      </ul>

      {#if groups.length > 0}
        <h2 class="disp">관계</h2>
        {#each groups as g (g.label)}
          <h3 class="sub group">{g.label}</h3>
          <ul class="plain">
            {#each g.items as l (l.id + l.rel)}
              <li>
                <a class="pageref" class:gone={l.status === 'retired' || l.status === 'superseded'} href={href({ name: 'memory', id: l.id })}>{l.title}</a>
                <span class="sub small">{kindLabel(l.kind)}</span>
                {#if l.rel === 'affects' && l.props && 'fixed' in l.props}<span class="st">{l.props.fixed === true ? '해결됨' : '미해결'}</span>{/if}
              </li>
            {/each}
          </ul>
        {/each}
      {/if}

      <h2 class="disp"><Icon name="clock-counter-clockwise" size={20} />이력</h2>
      <ol class="history">
        {#each pensieve.history as h, i (i)}
          {@const open = SNAPSHOT_ACTIONS.has(h.action)}
          {@const snap = pensieve.snapshots[h.rev]}
          <li>
            <svelte:element this={open ? 'button' : 'div'} type={open ? 'button' : undefined} class="line" class:open aria-expanded={open ? shown === h.rev : undefined} onclick={open ? () => toggle(h.rev) : undefined} role={open ? undefined : 'group'}>
              <span class="what">
                <strong>{actionLabel(h.action)}</strong>
                {#if h.link}<span>{relLabel(h.link.rel, 'out')}: {h.link.title ?? '없는 기억'}</span>{/if}
                {#if open}<span class="sub small">버전 {h.rev}</span><span class="caret" class:down={shown === h.rev}><Icon name="caret-right" size={14} /></span>{/if}
              </span>
              <span class="sub small">{dateLabel(h.at)}{#if h.key}, {h.key}{/if}</span>
              {#if h.reason}<span class="reason">{h.reason}</span>{/if}
            </svelte:element>
            {#if open && shown === h.rev}
              <div class="snap" in:fade>
                {#if snap === 'error'}
                  <p class="sub">이 버전의 내용을 불러오지 못했어요.</p>
                {:else if snap}
                  <p class="snap-title">{snap.title}</p>
                  {#if snap.body.length > 0}<MemoryBody blocks={snap.body} />{:else}<p class="sub">본문 없음</p>{/if}
                {:else}
                  <p class="sub">불러오는 중</p>
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ol>
    </article>
  {:else if pensieve.entryState === 'missing'}
    <p class="note" in:fade>기억을 찾을 수 없어요. 삭제됐거나 주소가 맞지 않아요.</p>
  {:else if pensieve.entryState === 'error'}
    <div class="note" in:fade>
      <p>기억을 불러오지 못했어요.</p>
      <Button onclick={() => void pensieve.open(id)}>다시 시도</Button>
    </div>
  {/if}
</section>

<style>
  .memory { padding-top: 4px; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .acts { display: flex; gap: 4px; }
  .back { display: inline-flex; align-items: center; gap: 4px; min-height: 36px; font-size: var(--fs-small); }
  h1 { margin-top: 12px; font-size: var(--fs-title); overflow-wrap: anywhere; }
  h2 { display: flex; align-items: center; gap: 8px; margin-top: 36px; font-size: var(--fs-h3, 1.1rem); }
  .group { margin-top: 14px; font-size: var(--fs-small); font-weight: 500; }
  .gone { color: var(--sub); }
  .banner { margin-top: 12px; padding: 10px 14px; border-radius: var(--r); background: var(--sel); font-size: var(--fs-small); }
  .banner.warn, dd.warn { color: var(--danger); }
  .facts { display: grid; grid-template-columns: max-content 1fr; gap: 6px 16px; margin: 18px 0 20px; font-size: var(--fs-small); }
  .facts dt { color: var(--sub); }
  .facts dd { margin: 0; min-width: 0; }
  .code { font-family: var(--mono, monospace); }
  .wrap { overflow-wrap: anywhere; }
  .kind { padding: 0 8px; border-radius: var(--rt); font-weight: 500; }
  .tags { display: flex; flex-wrap: wrap; gap: 4px 8px; }
  .tag { color: var(--sub); }
  .plain { display: flex; flex-direction: column; gap: 8px; margin: 10px 0 0; padding: 0; list-style: none; }
  .plain li { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; }
  .src { padding: 0 8px; border: 1px solid var(--line); border-radius: var(--rt); font-size: var(--fs-small); }
  .small { font-size: var(--fs-small); }
  .st { padding: 0 8px; border: 1px solid var(--line); border-radius: var(--rt); color: var(--sub); font-size: var(--fs-small); }
  .pageref { border-bottom: 1px solid var(--line); overflow-wrap: anywhere; }
  .history { margin: 10px 0 0; padding: 0; list-style: none; }
  .history li + li { border-top: 1px solid var(--line); }
  .line { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; width: 100%; padding: 10px 8px; margin: 0 -8px; border-radius: var(--r); text-align: left; }
  .what { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 8px; }
  .caret { display: inline-flex; align-self: center; color: var(--sub); transition: transform var(--t-fast) var(--ease); }
  .caret.down { transform: rotate(90deg); }
  .reason { font-size: var(--fs-small); overflow-wrap: anywhere; }
  .snap { margin: 0 0 12px; padding: 12px 14px; border-radius: var(--r); background: var(--panel); }
  .snap-title { font-weight: 600; }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 16vh; color: var(--sub); text-align: center; }
  @media (hover: hover) {
    button.line:hover { background: var(--sel); }
    .back:hover { color: var(--ink); }
    .pageref:hover { border-color: var(--ink); }
  }
</style>
