<script lang="ts">
  import PageTree from '../shell/tree/PageTree.svelte';
  import { treeFilter } from '../stores/tree-filter.svelte';
  import { href } from '../stores/route.svelte';
  import { session } from '../stores/session.svelte';
  import Avatar from '../ui/Avatar.svelte';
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
  <div class="top">
    <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo size={24} /></a>
    <button type="button" class="me" aria-label="프로필, 설정 열기" title={session.name} onclick={onsettings}><Avatar emoji={session.emoji} size={30} /></button>
  </div>
  <div class="find">
    <label class="pill">
      <Icon name="magnifying-glass" size={16} />
      <input type="search" aria-label="페이지 거르기" placeholder="페이지 찾기" autocomplete="off" spellcheck="false" value={treeFilter.query} {oninput} {onkeydown} oncompositionend={(e) => treeFilter.set(e.currentTarget.value)} />
    </label>
  </div>
  <nav class="pages" aria-label="페이지 트리"><PageTree drag filtered /></nav>
  <button type="button" class="set" onclick={onsettings}><Icon name="gear" size={20} />설정</button>
</aside>

<style>
  aside { position: fixed; left: 0; top: 0; bottom: 0; z-index: 40; display: flex; flex-direction: column; width: var(--side); background: var(--panel); border-right: 1px solid var(--line); }
  .top { display: flex; align-items: center; justify-content: space-between; margin: 10px 14px 14px; }
  .brand { display: flex; align-items: center; min-height: 44px; padding: 0 8px; border-radius: var(--r); transition: background-color var(--t-fast) var(--ease); }
  .me { display: grid; place-items: center; width: 38px; height: 38px; border-radius: 50%; transition: background-color var(--t-fast) var(--ease); }
  .me:active { transform: scale(var(--press)); }
  .find { padding: 0 8px 8px; }
  .pill { display: flex; align-items: center; gap: 6px; height: 34px; padding: 0 12px; border: 1px solid var(--line); border-radius: 999px; background: var(--raise); color: var(--sub); cursor: text; transition: border-color var(--t-fast) var(--ease), box-shadow var(--t-fast) var(--ease); }
  .pill:focus-within { border-color: var(--focus); box-shadow: 0 0 0 2px color-mix(in srgb, var(--focus) 25%, transparent); }
  .pill input { flex: 1; min-width: 0; height: 100%; padding: 0; border: 0; background: none; outline: none; color: var(--ink); font-size: var(--fs-small); }
  .pill input::placeholder { color: var(--sub); opacity: 0.8; }
  .pages { flex: 1; min-height: 0; overflow-y: auto; padding: 0 8px 12px; overscroll-behavior: contain; }
  .set { display: flex; align-items: center; gap: 10px; min-height: var(--tap); margin: 8px; padding: 0 12px; border-radius: var(--r); color: var(--sub); font-size: var(--fs-menu); transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  .set:active { transform: scale(var(--press)); }
  @media (hover: hover) {
    .brand:hover, .set:hover { background: var(--sel); color: var(--ink); }
    .me:hover :global(.avatar) { box-shadow: 0 0 0 2px var(--line); }
  }
</style>
