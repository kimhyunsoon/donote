<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../parts/Icon.svelte';
  import { CHAT, panes, TREE } from '../stores/panes.svelte';
  import { prompt } from '../stores/prompt.svelte';
  import { router } from '../stores/route.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import ChatPane from './ChatPane.svelte';
  import MainPane from './MainPane.svelte';
  import Resizer from './Resizer.svelte';
  import Sidebar from './Sidebar.svelte';
  import { hasFiles } from './drag';

  let chat: ChatPane | undefined = $state();
  let sidebar: Sidebar | undefined = $state();

  const chatVisible = $derived(prompt.open || (viewport.wide && panes.chatOpen));

  async function openChat(): Promise<void> {
    if (viewport.wide) panes.setChat(true);
    prompt.open = true;
    await tick();
    chat?.focus();
  }

  function closeChat(): void {
    prompt.open = false;
    if (viewport.wide) panes.setChat(false);
  }

  async function ask(path: string | null): Promise<void> {
    prompt.scopePath = path;
    await openChat();
  }

  // 대화 주소로 들어오면 대화 칸을 연다. 가운데에는 보던 문서가 남는다
  $effect(() => {
    if (router.current.name === 'chat') prompt.open = true;
  });

  function typing(t: EventTarget | null): boolean {
    return t instanceof HTMLElement && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));
  }

  // 받지 않는 자리에 파일을 놓아도 브라우저가 그 파일로 옮겨 가지 않게 한다
  function block(e: DragEvent): void {
    if (e.defaultPrevented || !hasFiles(e)) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'none';
  }

  async function onkeydown(e: KeyboardEvent): Promise<void> {
    if (e.isComposing) return;
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      await openChat();
    } else if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey && !typing(e.target)) {
      e.preventDefault();
      panes.setTree(true);
      await tick();
      sidebar?.focusSearch();
    } else if (e.key === 'Escape' && !e.defaultPrevented) {
      if (!viewport.wide && prompt.open) closeChat();
      else if (typing(e.target)) (e.target as HTMLElement).blur();
    }
  }
</script>

<svelte:window {onkeydown} ondragover={block} ondrop={block} />

<div class="shell" style:--tree="{panes.treeWidth}px" style:--chat="{panes.chatWidth}px">
  {#if panes.treeOpen}
    <aside class="tree" aria-label="문서 목록">
      <Sidebar bind:this={sidebar} onask={(p) => void ask(p)} />
    </aside>
    <Resizer
      label="문서 목록 폭"
      value={panes.treeWidth}
      range={TREE}
      direction={1}
      onresize={(w) => panes.resizeTree(w)}
      oncommit={() => panes.store()}
    />
  {/if}

  <div class="main">
    <MainPane onask={(p) => void ask(p)}>
      {#snippet start()}
        <button
          class="tool"
          aria-label={panes.treeOpen ? '문서 목록 접기' : '문서 목록 펴기'}
          aria-expanded={panes.treeOpen}
          onclick={() => panes.setTree(!panes.treeOpen)}><Icon name="side" /></button>
      {/snippet}
      {#snippet end()}
        <button
          class="tool"
          aria-label={chatVisible ? '대화 접기' : '대화 펴기'}
          aria-expanded={chatVisible}
          onclick={() => (chatVisible ? closeChat() : void openChat())}><Icon name="chat" /></button>
      {/snippet}
    </MainPane>
  </div>

  {#if chatVisible}
    <aside class="chat" class:overlay={!viewport.wide} aria-label="대화">
      <Resizer
        label="대화 폭"
        value={panes.chatWidth}
        range={CHAT}
        direction={-1}
        onresize={(w) => panes.resizeChat(w)}
        oncommit={() => panes.store()}
      />
      <ChatPane bind:this={chat} onclose={closeChat} />
    </aside>
  {/if}
</div>

<style>
  .shell { position: fixed; inset: 0; display: flex; }
  /* 두 칸을 최대로 넓혀도 가운데가 남게 화면 비율로도 제한한다 */
  .tree { width: min(var(--tree), 26vw); flex-shrink: 0; background: var(--side); min-height: 0; }
  .main { flex: 1; min-width: 0; min-height: 0; }
  .chat {
    width: min(var(--chat), 40vw);
    flex-shrink: 0;
    display: flex;
    min-height: 0;
    background: var(--bg);
  }
  .chat.overlay {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(var(--chat), 60vw);
    box-shadow: var(--shadow);
    z-index: 20;
  }
  .tool { width: 36px; height: 36px; display: grid; place-items: center; border-radius: 8px; color: var(--text-sub); }
  .tool:hover { background: var(--hover); }
  @media (pointer: coarse) {
    .tool { width: 44px; height: 44px; }
  }
</style>
