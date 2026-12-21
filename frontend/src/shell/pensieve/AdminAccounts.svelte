<script lang="ts">
  import { tick } from 'svelte';
  import { act, type Account, type Team } from '../../lib/admin';
  import { PASSWORD_MAX, PASSWORD_MIN } from '../../lib/password';
  import { company } from '../../lib/pensieve';
  import { confirm } from '../../stores/confirm.svelte';
  import { session } from '../../stores/session.svelte';
  import { toast } from '../../stores/toast.svelte';
  import Avatar from '../../ui/Avatar.svelte';
  import Button from '../../ui/Button.svelte';
  import CheckBox from '../../ui/CheckBox.svelte';
  import FormField from '../../ui/FormField.svelte';

  interface Props {
    accounts: Account[];
    teams: Team[];
    onchanged: () => Promise<void>;
  }
  let { accounts, teams, onchanged }: Props = $props();

  const here = $derived(accounts.filter((a) => !a.left));
  const gone = $derived(accounts.filter((a) => a.left));

  let busy = $state(false);
  /** 연 칸. 새 계정이거나 비밀번호를 다시 정할 계정의 번호 */
  let open = $state<'new' | number | null>(null);
  let username = $state('');
  let name = $state('');
  let password = $state('');
  let field: HTMLInputElement | undefined = $state();
  const strong = $derived([...password].length >= PASSWORD_MIN);

  async function show(what: 'new' | number): Promise<void> {
    username = name = password = '';
    open = what;
    await tick();
    field?.focus();
  }

  /** 바꾸고 목록을 다시 읽는다. 바꿨으면 true */
  async function run(work: () => Promise<boolean>): Promise<boolean> {
    if (busy) return false;
    busy = true;
    try {
      const done = await work();
      if (done) await onchanged();
      return done;
    } finally {
      busy = false;
    }
  }

  const at = (a: Account, what: string): string => `/accounts/${a.id}/${what}`;

  // 바꾸지 못했거나 그만두면 칸을 서버의 값으로 되돌린다
  async function move(a: Account, el: HTMLSelectElement): Promise<void> {
    if (!(await run(() => act(at(a, 'team'), { team: el.value || null })))) el.value = a.team ?? '';
  }

  async function setAdmin(a: Account, admin: boolean): Promise<void> {
    await run(async () => {
      const yes = await confirm.ask(
        admin
          ? { title: '관리자로 정할까요?', detail: `${company()} 기억을 승인 없이 고치고, 모든 계정과 팀을 관리할 수 있게 돼요.`, action: '정하기' }
          : { title: '관리자에서 뺄까요?', detail: `${company()} 기억을 바로 고치거나 이 화면을 쓸 수 없게 돼요.`, action: '빼기', danger: true },
      );
      return yes && act(at(a, 'admin'), { admin });
    });
  }

  async function remove(a: Account): Promise<void> {
    await run(async () => {
      const detail = `${a.name} (${a.username}): 로그인과 AI 연결이 바로 끊기고 팀과 관리자에서 빠져요. 쓴 글과 기억은 남고, 나중에 다시 넣을 수 있어요.`;
      return (await confirm.ask({ title: '이 계정을 뺄까요?', detail, action: '빼기', danger: true })) && act(at(a, 'remove'));
    });
  }

  async function restore(a: Account): Promise<void> {
    if (await run(() => act(at(a, 'restore')))) toast.show('계정을 다시 넣었어요. 팀과 AI 연결은 새로 정해 주세요.');
  }

  async function create(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!(await run(() => act('/accounts', { username: username.trim(), name, password })))) return;
    open = null;
    toast.show('계정을 만들었어요. 아이디와 비밀번호를 본인에게 알려 주세요.');
  }

  async function reset(e: SubmitEvent, a: Account): Promise<void> {
    e.preventDefault();
    if (!(await run(() => act(at(a, 'password'), { password })))) return;
    open = null;
    toast.show('비밀번호를 다시 정했어요. 본인에게 알려 주세요.');
  }
</script>

<div class="top">
  <p class="sub small grow">{here.length}명</p>
  {#if open !== 'new'}<Button small icon="plus" onclick={() => void show('new')}>계정 만들기</Button>{/if}
</div>
<!-- 비밀번호는 본인에게 알려 줄 것이라 적는 동안 보인다 -->
{#if open === 'new'}
  <form onsubmit={(e) => void create(e)}>
    <FormField label="아이디" bind:el={field} bind:value={username} maxlength={40} autocapitalize="none" />
    <FormField label="이름" bind:value={name} maxlength={20} />
    <FormField label="비밀번호" bind:value={password} placeholder="{PASSWORD_MIN}자 이상" maxlength={PASSWORD_MAX} autocapitalize="none" />
    <div class="end">
      <Button small onclick={() => (open = null)}>취소</Button>
      <Button small type="submit" variant="primary" disabled={busy || username.trim() === '' || name.trim() === '' || !strong}>만들기</Button>
    </div>
  </form>
{/if}

<ul>
  {#each here as a (a.id)}
    <li>
      <div class="line">
        <div class="who">
          <Avatar emoji={a.emoji} size={32} />
          <div class="names">
            <span>{a.name}{#if a.id === session.id}<span class="sub small me">나</span>{/if}</span>
            <span class="sub small">{a.username}</span>
          </div>
        </div>
        <div class="set">
          <select aria-label="{a.name} 팀" value={a.team ?? ''} disabled={busy} onchange={(e) => void move(a, e.currentTarget)}>
            <option value="">팀 없음</option>
            {#each teams as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
          </select>
          <label class="check"><CheckBox label="{a.name} 팀 오너" checked={a.team_owner} disabled={busy || a.team === null} onchange={(owner) => void run(() => act(at(a, 'owner'), { owner }))} />팀 오너</label>
          <label class="check"><CheckBox label="{a.name} 관리자" checked={a.admin} disabled={busy} onchange={(admin) => void setAdmin(a, admin)} />관리자</label>
        </div>
        <div class="acts">
          {#if a.id !== session.id}
            <Button small aria-label="{a.name} 비밀번호 다시 정하기" aria-expanded={open === a.id} onclick={() => (open === a.id ? (open = null) : void show(a.id))}>비밀번호</Button>
            <Button small disabled={busy} aria-label="{a.name} 계정 빼기" onclick={() => void remove(a)}>빼기</Button>
          {/if}
        </div>
      </div>
      {#if a.teams > 1}<p class="sub small">팀 {a.teams}개에 들어 있어요. 팀을 바꾸면 고른 팀 하나만 남아요.</p>{/if}
      {#if open === a.id}
        <form onsubmit={(e) => void reset(e, a)}>
          <FormField label="새 비밀번호" bind:el={field} bind:value={password} placeholder="{PASSWORD_MIN}자 이상" maxlength={PASSWORD_MAX} autocapitalize="none" />
          <p class="sub small">저장하면 이 계정은 모든 기기에서 로그아웃돼요.</p>
          <div class="end">
            <Button small onclick={() => (open = null)}>취소</Button>
            <Button small type="submit" variant="primary" disabled={busy || !strong}>저장</Button>
          </div>
        </form>
      {/if}
    </li>
  {/each}
</ul>

{#if gone.length > 0}
  <h2 class="disp">뺀 계정</h2>
  <ul>
    {#each gone as a (a.id)}
      <li class="line">
        <div class="names grow"><span>{a.name}</span><span class="sub small">{a.username}</span></div>
        <Button small disabled={busy} aria-label="{a.name} 계정 다시 넣기" onclick={() => void restore(a)}>다시 넣기</Button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .top { display: flex; align-items: center; gap: 12px; min-height: 54px; }
  .small { font-size: var(--fs-small); }
  h2 { margin: 28px 0 8px; font-size: var(--fs-h3); }
  li { padding: 10px 0; border-top: 1px solid var(--line); }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 16px; }
  .who { display: flex; flex: 1 1 160px; align-items: center; gap: 12px; min-width: 0; }
  .names { display: flex; flex-direction: column; min-width: 0; overflow-wrap: anywhere; }
  .me { margin-left: 8px; }
  .set { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 14px; }
  /* 단추가 없는 자기 줄도 고르는 칸이 다른 줄과 맞는다 */
  .acts { display: flex; justify-content: flex-end; gap: 6px; min-width: 146px; }
  .check { display: inline-flex; align-items: center; gap: 8px; min-height: var(--tap); font-size: var(--fs-small); white-space: nowrap; }
  select { width: 120px; min-height: max(32px, calc(var(--tap) - 8px)); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); font: inherit; font-size: var(--fs-small); }
  li form { margin: 10px 0 6px; }
  /* 좁으면 단추는 이름 옆에 두고 고르는 칸을 아랫줄로 내린다 */
  @media (max-width: 979.98px) {
    .who { flex-basis: 0; }
    .acts { min-width: 0; }
    .set { order: 1; flex-basis: 100%; }
  }
  form { display: flex; flex-direction: column; gap: 10px; max-width: 460px; margin: 4px 0 14px; padding: 14px 16px; border: 1px solid var(--line); border-radius: var(--r); }
  .end { display: flex; justify-content: flex-end; gap: 8px; }
</style>
