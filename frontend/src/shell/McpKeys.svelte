<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { dateLabel } from '../lib/dates';
  import { confirm } from '../stores/confirm.svelte';
  import { toast } from '../stores/toast.svelte';
  import Button from '../ui/Button.svelte';
  import Segmented from '../ui/Segmented.svelte';

  // 외부 AI 가 붙는 키. 키 글은 만든 직후 한 번만 보인다
  interface Key {
    id: number;
    name: string;
    prefix: string;
    scopes: string[];
    created_at: string;
    last_used_at: string | null;
  }

  type Level = 'none' | 'read' | 'write';

  const LEVELS: { value: Level; label: string }[] = [
    { value: 'none', label: '안 씀' },
    { value: 'read', label: '읽기' },
    { value: 'write', label: '읽고 쓰기' },
  ];
  const AREAS = [
    { id: 'pages', label: '페이지' },
    { id: 'pensieve', label: 'Pensieve' },
  ] as const;

  const NAME_MAX = 40;
  const address = `${location.origin}/api/mcp`;

  let list = $state.raw<Key[] | null>(null);
  let error = $state('');

  let making = $state(false);
  let busy = $state(false);
  let name = $state('');
  let levels = $state<Record<(typeof AREAS)[number]['id'], Level>>({ pages: 'read', pensieve: 'none' });
  let nameField: HTMLInputElement | undefined = $state();

  /** 방금 만든 키. 닫으면 다시 볼 수 없다 */
  let made = $state<{ name: string; secret: string } | null>(null);

  const ready = $derived(name.trim() !== '' && AREAS.some((a) => levels[a.id] !== 'none'));

  function levelOf(k: Key, area: string): Level {
    if (k.scopes.includes(`${area}:write`)) return 'write';
    return k.scopes.includes(`${area}:read`) ? 'read' : 'none';
  }

  function scopeText(k: Key): string {
    return AREAS.flatMap((a) => {
      const l = levelOf(k, a.id);
      return l === 'none' ? [] : [`${a.label} ${l === 'write' ? '읽고 쓰기' : '읽기'}`];
    }).join(', ');
  }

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
    name = '';
    levels = { pages: 'read', pensieve: 'none' };
    making = true;
    await tick();
    nameField?.focus();
  }

  async function create(): Promise<void> {
    if (!ready || busy) return;
    busy = true;
    const scopes = AREAS.flatMap((a) => (levels[a.id] === 'none' ? [] : [`${a.id}:${levels[a.id]}`]));
    try {
      const got = await api<{ key: Key; secret: string }>('/api/mcp/keys', { method: 'POST', body: JSON.stringify({ name, scopes }) });
      made = { name: got.key.name, secret: got.secret };
      making = false;
      list = [got.key, ...(list ?? [])];
    } catch (e) {
      toast.show(e instanceof ApiError && e.code === 'invalid_name' ? `이름은 ${NAME_MAX}자까지 한 줄로 적어 주세요.` : e instanceof ApiError ? e.message : '키를 만들지 못했어요.');
    } finally {
      busy = false;
    }
  }

  async function revoke(k: Key): Promise<void> {
    const detail = `${k.name} 키로 붙은 AI 는 더 이상 donote 를 쓰지 못해요. 되돌릴 수 없어요.`;
    if (!(await confirm.ask({ title: '이 키를 폐기할까요?', detail, action: '폐기', danger: true }))) return;
    try {
      await api(`/api/mcp/keys/${k.id}`, { method: 'DELETE' });
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 404)) {
        toast.show(e instanceof ApiError ? e.message : '폐기하지 못했어요.');
        return;
      }
    }
    list = list?.filter((x) => x.id !== k.id) ?? null;
  }

  async function copy(text: string, what: string, field: HTMLInputElement | undefined): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      toast.show(`${what}를 복사했어요.`);
    } catch {
      field?.select();
      toast.show(`복사하지 못했어요. ${what}를 골라 복사해 주세요.`);
    }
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

  let secretField: HTMLInputElement | undefined = $state();
  let addressField: HTMLInputElement | undefined = $state();

  onMount(() => void load());
</script>

<section>
  <div class="top">
    <div class="grow">
      <h3>MCP 연결</h3>
      <p class="sub small">외부 AI 가 키로 donote 에 붙어요. 키마다 할 수 있는 일을 골라요.</p>
    </div>
    {#if !making}<Button small icon="plus" onclick={() => void start()}>키 만들기</Button>{/if}
  </div>

  {#if making}
    <div class="box">
      <label class="field">
        <span>이름</span>
        <input bind:this={nameField} bind:value={name} maxlength={NAME_MAX} placeholder="예: 노트북 Claude" {onkeydown} />
      </label>
      {#each AREAS as a (a.id)}
        <div class="field">
          <span>{a.label}</span>
          <Segmented label={a.label} options={LEVELS} value={levels[a.id]} onchange={(v) => (levels[a.id] = v)} />
        </div>
      {/each}
      <div class="acts">
        <Button small onclick={() => (making = false)}>취소</Button>
        <Button small variant="primary" disabled={!ready || busy} onclick={() => void create()}>만들기</Button>
      </div>
    </div>
  {/if}

  {#if made}
    <div class="box">
      <p class="small"><b>{made.name}</b> 키를 만들었어요. 키는 지금 한 번만 보여요. 복사해 AI 의 연결 설정에 넣어 주세요.</p>
      <div class="field">
        <span>키</span>
        <div class="addr">
          <input bind:this={secretField} readonly value={made.secret} aria-label="키" onfocus={(e) => e.currentTarget.select()} />
          <Button small onclick={() => void copy(made?.secret ?? '', '키', secretField)}>복사</Button>
        </div>
      </div>
      <div class="field">
        <span>서버 주소</span>
        <div class="addr">
          <input bind:this={addressField} readonly value={address} aria-label="서버 주소" onfocus={(e) => e.currentTarget.select()} />
          <Button small onclick={() => void copy(address, '주소', addressField)}>복사</Button>
        </div>
      </div>
      <div class="acts"><Button small onclick={() => (made = null)}>닫기</Button></div>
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
          <div class="grow">
            <div class="name">{k.name}</div>
            <div class="sub small">{scopeText(k)}</div>
            <div class="sub small meta"><span class="num">{k.prefix}…</span><span>{k.last_used_at ? `마지막 사용 ${dateLabel(k.last_used_at)}` : '아직 쓰지 않았어요'}</span></div>
          </div>
          <Button small aria-label="{k.name} 키 폐기" onclick={() => void revoke(k)}>폐기</Button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section { padding-bottom: 4px; }
  .top { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; padding-top: 20px; border-top: 1px solid var(--line); }
  .grow { flex: 1; min-width: 0; }
  h3 { font-weight: 500; }
  .small { font-size: var(--fs-small); }
  .empty { padding: 4px 0 8px; }
  .box { display: flex; flex-direction: column; gap: 12px; margin-bottom: 12px; padding: 14px 16px; border: 1px solid var(--line); border-radius: var(--r); }
  .field { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 6px 16px; }
  .field > span { flex-shrink: 0; }
  .field > input, .addr { flex: 1; min-width: 200px; max-width: 420px; }
  .addr { display: flex; gap: 8px; }
  input { min-width: 0; min-height: var(--tap); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); font-size: var(--fs-small); }
  .addr input { flex: 1; }
  input:focus-visible { outline: 2px solid var(--focus); outline-offset: -1px; }
  .acts { display: flex; justify-content: flex-end; gap: 8px; }
  li { display: flex; align-items: center; gap: 12px; min-height: 54px; padding: 8px 0; border-top: 1px solid var(--line); }
  .meta { display: flex; flex-wrap: wrap; gap: 0 10px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
