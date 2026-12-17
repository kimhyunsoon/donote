<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { dateLabel } from '../lib/dates';
  import { confirm } from '../stores/confirm.svelte';
  import { toast } from '../stores/toast.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';
  import Modal from '../ui/Modal.svelte';
  import Segmented from '../ui/Segmented.svelte';
  import CopyField from './CopyField.svelte';
  import McpGuide from './McpGuide.svelte';

  // 외부 AI 가 붙는 키. 키 글은 만든 직후 한 번만 보인다
  interface Key {
    id: number;
    name: string;
    prefix: string;
    scopes: string[];
    created_at: string;
    last_used_at: string | null;
    /** 이 키로 떠올리기 훅을 깐 기기 수 */
    devices: number;
  }

  type Level = 'none' | 'read' | 'write' | 'recall';
  type Area = 'pages' | 'pensieve';
  type Levels = Record<Area, Level>;

  const LEVELS: { value: Level; label: string }[] = [
    { value: 'none', label: '안 씀' },
    { value: 'read', label: '읽기' },
    { value: 'write', label: '읽고 쓰기' },
  ];
  // 떠올리기는 Claude Code 훅만 쓰는 Pensieve 키다. 도구는 쓰지 못하고 명령이 실패할 때 기억 제목만 받는다
  const RECALL = { value: 'recall' as Level, label: '떠올리기만' };
  const AREAS: { id: Area; label: string; levels: { value: Level; label: string }[] }[] = [
    { id: 'pages', label: '페이지', levels: LEVELS },
    { id: 'pensieve', label: 'Pensieve', levels: [...LEVELS, RECALL] },
  ];
  const LABELS: Record<Level, string> = { none: '안 씀', read: '읽기', write: '읽고 쓰기', recall: '떠올리기만' };

  const NAME_MAX = 40;
  const address = `${location.origin}/api/mcp`;

  let list = $state.raw<Key[] | null>(null);
  let error = $state('');

  let making = $state(false);
  let busy = $state(false);
  let name = $state('');
  let levels = $state<Levels>({ pages: 'read', pensieve: 'none' });
  let nameField: HTMLInputElement | undefined = $state();

  /** 방금 만든 키. 닫으면 다시 볼 수 없다 */
  let made = $state<{ name: string; secret: string } | null>(null);

  /** 권한을 고치는 키와 고르는 중인 값 */
  let editing = $state<number | null>(null);
  let draft = $state<Levels>({ pages: 'none', pensieve: 'none' });

  let guide = $state(false);
  let guideModal: Modal | undefined = $state();

  const any = (l: Levels): boolean => AREAS.some((a) => l[a.id] !== 'none');
  const ready = $derived(name.trim() !== '' && any(levels));

  function levelsOf(k: Key): Levels {
    const one = (area: Area): Level =>
      k.scopes.includes(`${area}:write`) ? 'write' : k.scopes.includes(`${area}:read`) ? 'read' : k.scopes.includes(`${area}:recall`) ? 'recall' : 'none';
    return { pages: one('pages'), pensieve: one('pensieve') };
  }

  function chips(k: Key): string[] {
    const l = levelsOf(k);
    return AREAS.flatMap((a) => (l[a.id] === 'none' ? [] : [`${a.label} ${LABELS[l[a.id]]}`]));
  }

  const scopesOf = (l: Levels): string[] => AREAS.flatMap((a) => (l[a.id] === 'none' ? [] : [`${a.id}:${l[a.id]}`]));

  async function load(): Promise<void> {
    error = '';
    try {
      list = (await api<{ keys: Key[] }>('/api/mcp/keys')).keys;
    } catch (e) {
      error = e instanceof ApiError ? e.message : '키를 불러오지 못했어요.';
    }
  }

  async function start(): Promise<void> {
    made = null;
    editing = null;
    name = '';
    levels = { pages: 'read', pensieve: 'none' };
    making = true;
    await tick();
    nameField?.focus();
  }

  async function create(): Promise<void> {
    if (!ready || busy) return;
    busy = true;
    try {
      const got = await api<{ key: Key; secret: string }>('/api/mcp/keys', { method: 'POST', body: JSON.stringify({ name, scopes: scopesOf(levels) }) });
      made = { name: got.key.name, secret: got.secret };
      making = false;
      list = [got.key, ...(list ?? [])];
    } catch (e) {
      toast.show(e instanceof ApiError && e.code === 'invalid_name' ? `이름은 ${NAME_MAX}자까지 한 줄로 적어 주세요.` : e instanceof ApiError ? e.message : '키를 만들지 못했어요.');
    } finally {
      busy = false;
    }
  }

  function edit(k: Key): void {
    making = false;
    draft = levelsOf(k);
    editing = k.id;
  }

  async function save(k: Key): Promise<void> {
    if (!any(draft) || busy) return;
    busy = true;
    try {
      const got = await api<{ key: Key }>(`/api/mcp/keys/${k.id}/scopes`, { method: 'POST', body: JSON.stringify({ scopes: scopesOf(draft) }) });
      list = list?.map((x) => (x.id === k.id ? got.key : x)) ?? null;
      editing = null;
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) {
        editing = null;
        await load();
      } else toast.show(e instanceof ApiError ? e.message : '권한을 바꾸지 못했어요.');
    } finally {
      busy = false;
    }
  }

  async function revoke(k: Key): Promise<void> {
    const devices = k.devices > 0 ? ' 이 키로 연결된 기기의 떠올리기 훅도 함께 멈춰요.' : '';
    const detail = `${k.name} 키로 붙은 AI 는 더 이상 donote 를 쓰지 못해요.${devices} 되돌릴 수 없어요.`;
    if (!(await confirm.ask({ title: '이 키를 폐기할까요?', detail, action: '폐기', danger: true }))) return;
    try {
      await api(`/api/mcp/keys/${k.id}`, { method: 'DELETE' });
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 404)) {
        toast.show(e instanceof ApiError ? e.message : '폐기하지 못했어요.');
        return;
      }
    }
    if (editing === k.id) editing = null;
    list = list?.filter((x) => x.id !== k.id) ?? null;
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.isComposing) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      void create();
    } else if (e.key === 'Escape') {
      // 설정 창까지 닫히지 않게 한다
      e.preventDefault();
      e.stopPropagation();
      making = false;
    }
  }

  onMount(() => void load());
</script>

{#snippet pick(value: Levels)}
  {#each AREAS as a (a.id)}
    <div class="field">
      <span>{a.label}</span>
      <Segmented label={a.label} options={a.levels} value={value[a.id]} onchange={(v) => (value[a.id] = v)} />
    </div>
  {/each}
{/snippet}

<section>
  <div class="top">
    <div class="grow">
      <h3>MCP 연결</h3>
    </div>
    <div class="acts">
      <Button small onclick={() => (guide = true)}>연결 방법</Button>
      {#if !making}<Button small icon="plus" onclick={() => void start()}>키 만들기</Button>{/if}
    </div>
  </div>

  {#if making}
    <div class="box">
      <label class="field">
        <span>이름</span>
        <input bind:this={nameField} bind:value={name} maxlength={NAME_MAX} placeholder="예: 노트북 Claude" {onkeydown} />
      </label>
      {@render pick(levels)}
      <div class="acts end">
        <Button small onclick={() => (making = false)}>취소</Button>
        <Button small variant="primary" disabled={!ready || busy} onclick={() => void create()}>만들기</Button>
      </div>
    </div>
  {/if}

  {#if made}
    <div class="box">
      <p class="small"><b>{made.name}</b> 키를 만들었어요. 키는 지금 한 번만 보여요.</p>
      <div class="field"><span>키</span><div class="wide"><CopyField label="키" value={made.secret} mono /></div></div>
      <McpGuide />
      <div class="acts end"><Button small onclick={() => (made = null)}>닫기</Button></div>
    </div>
  {/if}

  {#if error}
    <p class="sub small">{error}</p>
    <Button small onclick={() => void load()}>다시 시도</Button>
  {:else if list?.length === 0}
    {#if !making && !made}<p class="sub small empty">아직 만든 키가 없어요.</p>{/if}
  {:else if list}
    <ul>
      {#each list as k (k.id)}
        <li>
          <div class="row">
            <div class="grow">
              <div class="name">{k.name}</div>
              <div class="chips">
                {#each chips(k) as c (c)}<span class="chip">{c}</span>{/each}
              </div>
              <div class="sub small meta"><span class="num">{k.prefix}…</span><span>{k.last_used_at ? `마지막 사용 ${dateLabel(k.last_used_at)}` : '아직 쓰지 않았어요'}</span>{#if k.devices > 0}<span>연결된 기기 {k.devices}대</span>{/if}</div>
            </div>
            <div class="acts">
              <Button small aria-label="{k.name} 키 권한 바꾸기" aria-expanded={editing === k.id} onclick={() => (editing === k.id ? (editing = null) : edit(k))}>권한</Button>
              <Button small aria-label="{k.name} 키 폐기" onclick={() => void revoke(k)}>폐기</Button>
            </div>
          </div>
          {#if editing === k.id}
            <div class="box edit">
              {@render pick(draft)}
              <div class="acts end">
                <Button small onclick={() => (editing = null)}>취소</Button>
                <Button small variant="primary" disabled={!any(draft) || busy} onclick={() => void save(k)}>저장</Button>
              </div>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

{#if guide}
  <Modal bind:this={guideModal} label="연결 방법" wide onclosed={() => (guide = false)}>
    <div class="guide">
      <div class="head">
        <h2 class="title">연결 방법</h2>
        <button type="button" class="close" aria-label="닫기" onclick={() => guideModal?.close()}><Icon name="x" /></button>
      </div>
      <McpGuide />
    </div>
  </Modal>
{/if}

<style>
  section { padding-bottom: 4px; }
  .top { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; margin-bottom: 10px; padding-top: 20px; border-top: 1px solid var(--line); }
  .grow { flex: 1 1 0; min-width: 0; }
  .top > .grow { flex-basis: 260px; }
  h3 { font-weight: 500; }
  .small { font-size: var(--fs-small); }
  .empty { padding: 4px 0 8px; }
  .box { display: flex; flex-direction: column; gap: 12px; margin-bottom: 12px; padding: 14px 16px; border: 1px solid var(--line); border-radius: var(--r); }
  .box.edit { margin: 0 0 10px; }
  .field { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 6px 16px; }
  .field > span { flex-shrink: 0; }
  .field > input, .wide { flex: 1; min-width: 200px; max-width: 420px; }
  input { min-width: 0; min-height: var(--tap); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); font-size: var(--fs-small); }
  input:focus-visible { outline: 2px solid var(--focus); outline-offset: -1px; }
  .acts { display: flex; gap: 8px; }
  .end { justify-content: flex-end; }
  li { border-top: 1px solid var(--line); }
  .row { display: flex; align-items: center; gap: 12px; min-height: 54px; padding: 10px 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin: 4px 0; }
  .chip { padding: 1px 8px; border-radius: 999px; background: var(--sel); color: var(--ink); font-size: var(--fs-small); }
  .meta { display: flex; flex-wrap: wrap; gap: 0 10px; }
  .guide { height: 100%; padding: 0 28px 28px; overflow-y: auto; }
  .guide .head { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; justify-content: space-between; padding: 18px 0 12px; background: var(--raise); }
  .title { font-size: var(--fs-h2); }
  .close { display: grid; place-items: center; width: var(--tap); height: var(--tap); border-radius: var(--r); color: var(--sub); }
  @media (hover: hover) {
    .close:hover { background: var(--sel); color: var(--ink); }
  }
</style>
