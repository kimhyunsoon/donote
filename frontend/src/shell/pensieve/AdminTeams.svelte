<script lang="ts">
  import { tick } from 'svelte';
  import { act, type Team } from '../../lib/admin';
  import Button from '../../ui/Button.svelte';

  let { teams, onchanged }: { teams: Team[]; onchanged: () => Promise<void> } = $props();

  const NAME_MAX = 40;

  /** 이름을 적는 팀. new 는 새 팀 */
  let editing = $state<string | null>(null);
  let name = $state('');
  let busy = $state(false);
  let field: HTMLInputElement | undefined = $state();

  async function edit(id: string, now: string): Promise<void> {
    editing = id;
    name = now;
    await tick();
    field?.focus();
  }

  async function save(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (busy || editing === null || name.trim() === '') return;
    busy = true;
    try {
      if (!(await act(editing === 'new' ? '/teams' : `/teams/${editing}`, { name }))) return;
      editing = null;
      await onchanged();
    } finally {
      busy = false;
    }
  }

  function onkeydown(e: KeyboardEvent): void {
    if (!e.isComposing && e.key === 'Escape') editing = null;
  }
</script>

{#snippet form(action: string)}
  <form onsubmit={(e) => void save(e)}>
    <input bind:this={field} bind:value={name} maxlength={NAME_MAX} aria-label="팀 이름" placeholder="팀 이름" autocomplete="off" spellcheck="false" {onkeydown} />
    <Button small onclick={() => (editing = null)}>취소</Button>
    <Button small type="submit" variant="primary" disabled={busy || name.trim() === ''}>{action}</Button>
  </form>
{/snippet}

<div class="top">
  <p class="sub small grow">팀 기억은 팀 오너가 승인해요. 구성원과 오너는 계정에서 정해요.</p>
  {#if editing !== 'new'}<Button small icon="plus" onclick={() => void edit('new', '')}>팀 만들기</Button>{/if}
</div>
{#if editing === 'new'}<div class="making">{@render form('만들기')}</div>{/if}
{#if teams.length === 0 && editing !== 'new'}<p class="sub empty">아직 팀이 없어요.</p>{/if}
<ul>
  {#each teams as t (t.id)}
    <li>
      {#if editing === t.id}
        {@render form('저장')}
      {:else}
        <div class="grow">
          <div class="name">{t.name}</div>
          <div class="sub small">{t.members}명, {#if t.owners.length > 0}오너 {t.owners.join(', ')}{:else}<span class="danger">오너 없음</span>{/if}</div>
        </div>
        <Button small aria-label="{t.name} 이름 바꾸기" onclick={() => void edit(t.id, t.name)}>이름 바꾸기</Button>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .top { display: flex; align-items: center; gap: 12px; min-height: 54px; }
  .small { font-size: var(--fs-small); }
  .making { padding: 4px 0 12px; }
  form { display: flex; flex: 1; min-width: 0; align-items: center; gap: 8px; }
  input { flex: 1; min-width: 0; min-height: var(--tap); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); }
  input:focus-visible { outline: 2px solid var(--focus); outline-offset: -1px; }
  li { display: flex; align-items: center; gap: 12px; min-height: 68px; padding: 8px 0; border-top: 1px solid var(--line); }
  .name { overflow-wrap: anywhere; }
  .empty { padding: 24px 0; text-align: center; }
</style>
