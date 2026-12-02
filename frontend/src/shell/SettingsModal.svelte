<script lang="ts">
  import type { IconName } from '../icons';
  import { session } from '../stores/session.svelte';
  import Icon from '../ui/Icon.svelte';
  import Modal from '../ui/Modal.svelte';
  import type { SettingsPart } from '../ui/SettingsView.svelte';
  import Settings from './Settings.svelte';

  let { onclosed }: { onclosed: () => void } = $props();

  type Part = SettingsPart | 'files';

  const PARTS: { id: Part; label: string; icon: IconName }[] = [
    { id: 'account', label: '계정', icon: 'user-circle' },
    { id: 'screen', label: '화면', icon: 'palette' },
    { id: 'notify', label: '알림', icon: 'bell' },
    { id: 'link', label: '연결', icon: 'plugs' },
    { id: 'files', label: '파일', icon: 'file' },
  ];

  let part = $state<Part>('account');
  let modal: Modal | undefined = $state();

  const label = $derived(PARTS.find((p) => p.id === part)?.label ?? '');

  function onkeydown(e: KeyboardEvent): void {
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (step === 0) return;
    e.preventDefault();
    const i = (PARTS.findIndex((p) => p.id === part) + step + PARTS.length) % PARTS.length;
    part = PARTS[i]?.id ?? part;
    (e.currentTarget as HTMLElement).querySelectorAll('button')[i]?.focus();
  }
</script>

<Modal bind:this={modal} label="설정" wide {onclosed}>
  <div class="settings">
    <nav aria-label="설정">
      <p class="who">{session.username}</p>
      <div class="parts" role="tablist" aria-orientation="vertical" tabindex="-1" {onkeydown}>
        {#each PARTS as p (p.id)}
          <button type="button" role="tab" aria-selected={p.id === part} tabindex={p.id === part ? 0 : -1} class:on={p.id === part} onclick={() => (part = p.id)}><Icon name={p.icon} size={18} />{p.label}</button>
        {/each}
      </div>
    </nav>
    <div class="side" role="tabpanel" aria-label={label}>
      <div class="head">
        <h2 class="disp">{label}</h2>
        <button type="button" class="close" aria-label="닫기" onclick={() => modal?.close()}><Icon name="x" /></button>
      </div>
      {#key part}
        <div class="pane"><Settings only={part} /></div>
      {/key}
    </div>
  </div>
</Modal>

<style>
  .settings { display: grid; grid-template-columns: 220px minmax(0, 1fr); height: 100%; }
  nav { display: flex; flex-direction: column; gap: 6px; padding: 20px 10px; background: var(--panel); border-right: 1px solid var(--line); overflow-y: auto; }
  .who { padding: 0 12px 6px; font-size: var(--fs-small); color: var(--sub); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .parts { display: flex; flex-direction: column; gap: 2px; outline: none; }
  .parts button { display: flex; align-items: center; gap: 10px; min-height: 36px; padding: 0 12px; border-radius: var(--r); color: var(--sub); font-size: var(--fs-menu); text-align: left; transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .parts .on { background: var(--sel); color: var(--ink); font-weight: 600; }
  .side { display: flex; flex-direction: column; min-width: 0; overflow-y: auto; }
  .head { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; justify-content: space-between; padding: 18px 18px 6px 32px; background: var(--raise); }
  h2 { font-size: var(--fs-h2); }
  .close { display: grid; place-items: center; width: var(--tap); height: var(--tap); border-radius: var(--r); color: var(--sub); }
  .pane { padding: 0 12px 28px; animation: in var(--t) var(--ease); }
  .pane :global(.frame) { padding: 0 20px; border: 0; background: none; }
  .pane > :global(section) { padding-left: 20px; padding-right: 20px; }
  @keyframes in { from { opacity: 0; } }
  @media (hover: hover) {
    .parts button:hover:not(.on), .close:hover { background: var(--sel); color: var(--ink); }
  }
</style>
