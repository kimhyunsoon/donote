<script lang="ts">
  import { onMount } from 'svelte';
  import { load, save } from '../../lib/storage';
  import { KINDS, KIND_LABEL, type MemoryKind } from '../../lib/pensieve';
  import { pensieve } from '../../stores/pensieve.svelte';
  import { href, router } from '../../stores/route.svelte';
  import Icon from '../../ui/Icon.svelte';

  /** 트리 시트처럼 닫힌 뒤에 옮겨 가야 할 때 */
  let { away }: { away?: (run: () => void) => void } = $props();

  const KEY = 'pensieve-open';
  let open = $state(load(KEY, false));

  onMount(() => {
    if (!pensieve.known) void pensieve.load();
  });

  function fold(): void {
    open = !open;
    save(KEY, open);
  }

  /** 그 거르기로 목록을 연다 */
  function go(e: MouseEvent, next: { kind: MemoryKind | null; due: boolean }): void {
    e.preventDefault();
    const run = (): void => {
      pensieve.filter({ kind: next.kind, due: next.due, all: false });
      if (router.current.name !== 'pensieve') router.go({ name: 'pensieve' });
    };
    if (away) away(run);
    else run();
  }
</script>

<div class="group">
  <button type="button" class="head" aria-expanded={open} onclick={fold}>
    <Icon name="brain" size={18} />
    <span class="name">Pensieve</span>
    <span class="lock" title="AI 가 쓰고 사람은 읽기만 해요"><Icon name="lock-simple" size={14} /></span>
    <span class="grow"></span>
    <span class="caret" class:open><Icon name="caret-right" size={14} /></span>
  </button>
  {#if open}
    <ul>
      <li><a href={href({ name: 'pensieve' })} onclick={(e) => go(e, { kind: null, due: false })}><span>전체</span><span class="num n">{pensieve.total}</span></a></li>
      {#each KINDS as k (k)}
        <li><a href={href({ name: 'pensieve' })} onclick={(e) => go(e, { kind: k, due: false })}><span>{KIND_LABEL[k]}</span><span class="num n">{pensieve.counts[k]}</span></a></li>
      {/each}
      {#if pensieve.overdue > 0}
        <li><a class="due" href={href({ name: 'pensieve' })} onclick={(e) => go(e, { kind: null, due: true })}><span>기한 지남</span><span class="num n">{pensieve.overdue}</span></a></li>
      {/if}
    </ul>
  {/if}
</div>

<style>
  /* 페이지가 아니라는 것이 보이게 트리와 다른 옅은 바탕을 둔다 */
  .group { margin: 0 8px 10px; padding: 4px; border-radius: var(--r); background: color-mix(in srgb, var(--g10) 28%, var(--panel)); }
  .head { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 36px; padding: 0 8px; border-radius: calc(var(--r) - 2px); color: var(--ink); font-size: var(--fs-small); font-weight: 600; text-align: left; }
  .lock { display: inline-flex; color: var(--sub); }
  .caret { display: inline-flex; color: var(--sub); transition: transform var(--t-fast) var(--ease); }
  .caret.open { transform: rotate(90deg); }
  ul { margin: 2px 0 2px; padding: 0; list-style: none; }
  a { display: flex; align-items: center; justify-content: space-between; min-height: 30px; padding: 0 8px 0 34px; border-radius: calc(var(--r) - 2px); color: var(--ink); font-size: var(--fs-small); }
  .n { color: var(--sub); }
  .due, .due .n { color: var(--danger); }
  @media (hover: hover) {
    .head:hover, a:hover { background: color-mix(in srgb, var(--ink) 6%, transparent); }
  }
  @media (pointer: coarse) {
    .head { min-height: 44px; }
    a { min-height: 40px; }
  }
</style>
