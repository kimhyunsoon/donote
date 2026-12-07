<script lang="ts">
  import PageTree from '../shell/tree/PageTree.svelte';
  import { treeFilter } from '../stores/tree-filter.svelte';
  import TextField from '../ui/TextField.svelte';
  import { href } from '../stores/route.svelte';
  import Icon from '../ui/Icon.svelte';
  import Logo from '../ui/Logo.svelte';

  let { onsettings }: { onsettings: () => void } = $props();

  function oninput(e: Event & { currentTarget: HTMLInputElement }): void {
    treeFilter.set(e.currentTarget.value, e instanceof InputEvent && e.isComposing);
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || e.isComposing || !treeFilter.active) return;
    e.preventDefault();
    e.stopPropagation();
    treeFilter.clear();
  }
</script>

<aside aria-label="페이지">
  <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo size={24} /></a>
  <div class="find">
    <TextField label="페이지 거르기" icon="magnifying-glass" type="search" autocomplete="off" spellcheck="false" value={treeFilter.query} {oninput} {onkeydown} oncompositionend={(e) => treeFilter.set(e.currentTarget.value)} />
  </div>
  <nav class="pages" aria-label="페이지 트리"><PageTree drag filtered /></nav>
  <button type="button" class="set" onclick={onsettings}><Icon name="gear" size={20} />설정</button>
</aside>

<style>
  aside { position: fixed; left: 0; top: 0; bottom: 0; z-index: 40; display: flex; flex-direction: column; width: var(--side); background: var(--panel); border-right: 1px solid var(--line); }
  .brand { display: flex; align-items: center; align-self: flex-start; min-height: 44px; margin: 18px 14px 14px; padding: 0 8px; border-radius: var(--r); transition: background-color var(--t-fast) var(--ease); }
  .find { padding: 0 8px 8px; font-size: var(--fs-menu); }
  .pages { flex: 1; min-height: 0; overflow-y: auto; padding: 0 8px 12px; overscroll-behavior: contain; }
  .set { display: flex; align-items: center; gap: 10px; min-height: var(--tap); margin: 8px; padding: 0 12px; border-radius: var(--r); color: var(--sub); font-size: var(--fs-menu); transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  .set:active { transform: scale(var(--press)); }
  @media (hover: hover) {
    .brand:hover, .set:hover { background: var(--sel); color: var(--ink); }
  }
</style>
