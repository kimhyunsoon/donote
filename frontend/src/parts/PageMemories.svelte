<script lang="ts">
  import { KIND_COLOR, STATUS_LABEL, kindLabel, layerLabel, type MemoryKind } from '../lib/pensieve';
  import { pensieve } from '../stores/pensieve.svelte';
  import { href } from '../stores/route.svelte';

  let { page }: { page: string } = $props();
  let open = $state(false);

  $effect(() => {
    void pensieve.loadPage(page);
    open = false;
  });

  const list = $derived(pensieve.onPage);
  const viaLabel = (via: readonly string[]): string => (via.includes('source') ? '이 페이지에서 나옴' : '');
</script>

{#if list.length > 0}
  <section class="mems">
    <button type="button" class="head" aria-expanded={open} onclick={() => (open = !open)}>
      <span class="tri" class:open aria-hidden="true"></span>
      <span>이 페이지를 가리키는 기억 {list.length}개</span>
    </button>
    {#if open}
      <ul>
        {#each list as m (m.id)}
          <li>
            <a href={href({ name: 'memory', id: m.id })}>
              <span class="kind g{KIND_COLOR[m.kind as MemoryKind] ?? 1}">{kindLabel(m.kind, m.subtype)}</span>
              <span class="title">{m.title}</span>
              {#if layerLabel(m.layer, m.layer_name)}<span class="st">{layerLabel(m.layer, m.layer_name)}</span>{/if}
              {#if m.status === 'overdue' || m.status === 'expired'}<span class="st warn">{STATUS_LABEL[m.status]}</span>{/if}
              {#if viaLabel(m.via)}<span class="sub via">{viaLabel(m.via)}</span>{/if}
            </a>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .mems { padding-top: 12px; border-top: 1px solid var(--line); font-size: var(--fs-small); }
  .head { display: flex; align-items: center; gap: 4px; min-height: var(--tap); color: var(--sub); }
  .tri { display: grid; place-items: center; width: 22px; height: 22px; }
  .tri::after { content: ''; border: 5px solid transparent; border-left: 7px solid currentColor; border-right: 0; transform: translateX(1.5px); transition: transform var(--t) var(--ease); }
  .tri.open::after { transform: translateY(1.5px) rotate(90deg); }
  ul { display: flex; flex-direction: column; margin-top: 4px; }
  a { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; min-height: var(--tap); padding: 4px 8px; border-radius: var(--rc); transition: background var(--t-fast) var(--ease); }
  .kind { padding: 0 8px; border-radius: var(--rt); font-weight: 500; }
  .title { min-width: 0; overflow-wrap: anywhere; }
  .st { padding: 0 8px; border: 1px solid var(--line); border-radius: var(--rt); color: var(--sub); }
  .st.warn { border-color: currentColor; color: var(--danger); }
  .via { margin-left: auto; }
  @media (hover: hover) {
    a:hover { background: var(--sel); }
    .head:hover { color: var(--ink); }
  }
</style>
