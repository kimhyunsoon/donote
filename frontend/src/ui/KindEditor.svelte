<script lang="ts">
  import { COLORS, pickColor, type Kind } from '../lib/kinds';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    kinds: readonly Kind[];
    /** 같은 표의 모든 구분. 새 색은 이것과 겹치지 않게 고른다 */
    all?: readonly Kind[];
    /** 이름, 색, 순서가 바뀐 전체 목록 */
    onchange: (kinds: Kind[]) => void;
    onremove: (kind: Kind) => void;
    newId: () => string;
  }
  let { kinds, all = kinds, onchange, onremove, newId }: Props = $props();

  let coloring = $state<string | null>(null);
  let draft = $state('');
  let dragging = $state<string | null>(null);

  function patch(id: string, change: Partial<Kind>): void {
    onchange(kinds.map((k) => (k.id === id ? { ...k, ...change } : k)));
  }

  function rename(k: Kind, input: HTMLInputElement): void {
    const name = input.value.trim();
    if (name === '' || kinds.some((x) => x.id !== k.id && x.name === name)) input.value = k.name;
    else if (name !== k.name) patch(k.id, { name });
  }

  function add(): void {
    const name = draft.trim();
    if (name === '' || kinds.some((k) => k.name === name)) return;
    onchange([...kinds, { id: newId(), name, color: pickColor(all) }]);
    draft = '';
  }

  function move(id: string, to: number): void {
    const from = kinds.findIndex((k) => k.id === id);
    const k = kinds[from];
    if (!k || to < 0 || to >= kinds.length || to === from) return;
    const next = kinds.filter((x) => x.id !== id);
    next.splice(to, 0, k);
    onchange(next);
  }

  function onmove(e: PointerEvent): void {
    if (dragging === null) return;
    const row = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-kind]');
    const to = kinds.findIndex((k) => k.id === row?.dataset.kind);
    if (to >= 0) move(dragging, to);
  }

  function handleKey(e: KeyboardEvent, i: number, id: string): void {
    const step = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (step === 0) return;
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    move(id, i + step);
    requestAnimationFrame(() => handle.focus());
  }
</script>

<div class="cap">구분 목록</div>
<ul>
  {#each kinds as k, i (k.id)}
    <li data-kind={k.id} class:drag={dragging === k.id}>
      <button
        type="button"
        class="handle"
        aria-label="{k.name} 순서 바꾸기"
        onpointerdown={(e) => {
          dragging = k.id;
          e.currentTarget.setPointerCapture(e.pointerId);
        }}
        onpointermove={onmove}
        onpointerup={() => (dragging = null)}
        onpointercancel={() => (dragging = null)}
        onkeydown={(e) => handleKey(e, i, k.id)}
      ></button>
      <button type="button" class="swatch g{k.color}" aria-label="{k.name} 색 바꾸기" aria-expanded={coloring === k.id} onclick={() => (coloring = coloring === k.id ? null : k.id)}></button>
      <input
        value={k.name}
        aria-label="구분 이름"
        maxlength="40"
        onblur={(e) => rename(k, e.currentTarget)}
        onkeydown={(e) => e.key === 'Enter' && !e.isComposing && e.currentTarget.blur()}
      />
      <Button small variant="ghost" icon="x" aria-label="{k.name} 지우기" onclick={() => onremove(k)} />
    </li>
    {#if coloring === k.id}
      <li class="palette" role="group" aria-label="색">
        {#each { length: COLORS }, c (c)}
          <button
            type="button"
            class="swatch g{c + 1}"
            aria-label="색 {c + 1}"
            aria-pressed={k.color === c + 1}
            onclick={() => {
              patch(k.id, { color: c + 1 });
              coloring = null;
            }}>{#if k.color === c + 1}<Icon name="check" size={14} />{/if}</button
          >
        {/each}
      </li>
    {/if}
  {/each}
</ul>
<div class="add">
  <Icon name="plus" size={17} />
  <input bind:value={draft} placeholder="새 구분" aria-label="새 구분" maxlength="40" onkeydown={(e) => e.key === 'Enter' && !e.isComposing && add()} />
  {#if draft.trim() !== ''}<Button small onclick={add}>넣기</Button>{/if}
</div>

<style>
  li, .add { display: flex; align-items: center; gap: 8px; min-height: var(--tap); padding-left: 4px; border-radius: var(--r); }
  li:focus-within:not(.palette) { background: var(--sel); }
  .drag { background: var(--sel); }
  .handle {
    width: 20px;
    height: 28px;
    flex-shrink: 0;
    border-radius: var(--rc);
    touch-action: none;
    cursor: grab;
    background: radial-gradient(circle, var(--sub) 1.4px, transparent 1.8px) 3px 4px / 7px 7px;
    background-clip: content-box;
    padding: 4px 3px;
  }
  .swatch { display: grid; place-items: center; width: 22px; height: 22px; flex-shrink: 0; border-radius: 50%; }
  input { flex: 1; min-width: 0; padding: 0; border: 0; background: none; outline: none; font-size: var(--fs-menu); }
  .palette { display: grid; grid-template-columns: repeat(6, 1fr); justify-items: center; gap: 8px; padding: 8px 10px; }
  .palette .swatch { width: 30px; height: 30px; }
  .add { padding: 0 4px 0 14px; gap: 16px; border-top: 1px solid var(--line); border-radius: 0; margin-top: 4px; padding-top: 4px; }
  @media (pointer: coarse) {
    input { font-size: 16px; }
    .swatch { width: 28px; height: 28px; }
    .palette .swatch { width: 40px; height: 40px; }
  }
</style>
