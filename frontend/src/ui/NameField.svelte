<script lang="ts">
  import { tick } from 'svelte';
  import Button from './Button.svelte';

  interface Props {
    name: string;
    /** 저장한다. 거절되면 화면에 보일 까닭, 되면 빈 글 */
    onsave: (name: string) => Promise<string>;
  }
  let { name, onsave }: Props = $props();

  let editing = $state(false);
  let saving = $state(false);
  let draft = $state('');
  let error = $state('');
  let input: HTMLInputElement | undefined = $state();
  let change: HTMLButtonElement | undefined = $state();

  async function start(): Promise<void> {
    draft = name;
    error = '';
    editing = true;
    await tick();
    input?.focus();
    input?.select();
  }

  async function stop(): Promise<void> {
    editing = false;
    error = '';
    await tick();
    change?.focus();
  }

  async function save(): Promise<void> {
    if (saving) return;
    if (draft.trim() === name) return stop();
    saving = true;
    const why = await onsave(draft).finally(() => (saving = false));
    if (why === '') return stop();
    error = why;
    input?.focus();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.isComposing) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      void save();
    } else if (e.key === 'Escape') {
      // 설정 창까지 닫히지 않게 한다
      e.preventDefault();
      e.stopPropagation();
      void stop();
    }
  }
</script>

{#if editing}
  <div class="edit">
    <input
      bind:this={input}
      bind:value={draft}
      class="input"
      aria-label="이름"
      placeholder="이름"
      autocomplete="off"
      spellcheck="false"
      aria-invalid={error !== ''}
      aria-describedby={error ? 'name-error' : undefined}
      readonly={saving}
      {onkeydown}
    />
    <Button small variant="primary" disabled={saving} onclick={() => void save()}>저장</Button>
    <Button small disabled={saving} onclick={() => void stop()}>취소</Button>
  </div>
  {#if error}<p id="name-error" class="error" role="alert">{error}</p>{/if}
{:else}
  <span class="name">{name}</span>
  <Button small bind:el={change} onclick={() => void start()}>바꾸기</Button>
{/if}

<style>
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .edit { display: flex; align-items: center; gap: 6px; flex: 1 1 240px; min-width: 0; max-width: 360px; animation: show var(--t) var(--ease); }
  .input { flex: 1; min-width: 0; height: max(32px, calc(var(--tap) - 8px)); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); outline: none; transition: border-color var(--t-fast) var(--ease); }
  .input:focus { border-color: var(--focus); }
  .input[aria-invalid='true'] { border-color: var(--danger); }
  .error { flex-basis: 100%; color: var(--danger); font-size: var(--fs-small); text-align: right; animation: show var(--t) var(--ease); }
  @keyframes show { from { opacity: 0; } }
</style>
