<script lang="ts">
  import { tick } from 'svelte';
  import { PASSWORD_MAX, PASSWORD_MIN, PASSWORD_RULE } from '../lib/password';
  import Button from './Button.svelte';
  import FormField from './FormField.svelte';
  import SettingRow from './SettingRow.svelte';

  interface Props {
    /** 바꾼다. 거절되면 화면에 보일 까닭, 되면 빈 글 */
    onsave: (current: string, next: string) => Promise<string>;
  }
  let { onsave }: Props = $props();
  const uid = $props.id();

  let editing = $state(false);
  let saving = $state(false);
  let current = $state('');
  let next = $state('');
  let again = $state('');
  let error = $state('');
  let first: HTMLInputElement | undefined = $state();
  let change: HTMLButtonElement | undefined = $state();

  async function start(): Promise<void> {
    editing = true;
    await tick();
    first?.focus();
  }

  async function stop(): Promise<void> {
    editing = false;
    current = next = again = error = '';
    await tick();
    change?.focus();
  }

  async function save(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (saving) return;
    if ([...next].length < PASSWORD_MIN) error = PASSWORD_RULE;
    else if (next !== again) error = '새 비밀번호가 서로 달라요.';
    else {
      saving = true;
      error = await onsave(current, next).finally(() => (saving = false));
      if (error === '') await stop();
    }
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.isComposing || e.key !== 'Escape') return;
    // 설정 창까지 닫히지 않게 한다
    e.preventDefault();
    e.stopPropagation();
    void stop();
  }
</script>

<SettingRow label="비밀번호"><Button small bind:el={change} aria-label="비밀번호 바꾸기" aria-expanded={editing} onclick={() => void (editing ? stop() : start())}>{editing ? '닫기' : '바꾸기'}</Button></SettingRow>
{#if editing}
  <form onsubmit={(e) => void save(e)} aria-describedby={error ? `${uid}-error` : undefined}>
    <FormField label="지금 비밀번호" bind:el={first} bind:value={current} type="password" autocomplete="current-password" required readonly={saving} {onkeydown} />
    <FormField label="새 비밀번호" bind:value={next} type="password" placeholder="{PASSWORD_MIN}자 이상" autocomplete="new-password" maxlength={PASSWORD_MAX} required readonly={saving} {onkeydown} />
    <FormField label="한 번 더" bind:value={again} type="password" autocomplete="new-password" maxlength={PASSWORD_MAX} required readonly={saving} {onkeydown} />
    {#if error}<p id="{uid}-error" class="error" role="alert">{error}</p>{/if}
    <div class="end">
      <Button small disabled={saving} onclick={() => void stop()}>취소</Button>
      <Button small type="submit" variant="primary" disabled={saving}>저장</Button>
    </div>
  </form>
{/if}

<style>
  form { display: flex; flex-direction: column; gap: 10px; margin: 4px 0 14px; padding: 14px 16px; border: 1px solid var(--line); border-radius: var(--r); }
  .end { display: flex; justify-content: flex-end; gap: 8px; }
  .error { color: var(--danger); font-size: var(--fs-small); }
</style>
