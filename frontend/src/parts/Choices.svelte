<script lang="ts">
  interface Props {
    label: string;
    options: readonly string[];
    value: string[];
    /** 여러 개를 고를 수 있는지 */
    multiple?: boolean;
    /** 고른 것이 없으면 null */
    onset: (value: string | string[] | null) => void;
  }
  let { label, options, value, multiple = false, onset }: Props = $props();

  // 고른 것을 다시 누르면 비운다
  function pick(o: string): void {
    const on = value.includes(o);
    if (!multiple) return onset(on ? null : o);
    const next = on ? value.filter((v) => v !== o) : [...value, o];
    onset(next.length > 0 ? next : null);
  }
</script>

<div class="choices" role="group" aria-label={label}>
  {#each options as o, i (o)}
    <button class="c{i % 6}" class:on={value.includes(o)} aria-pressed={value.includes(o)} onclick={() => pick(o)}>{o}</button>
  {/each}
</div>

<style>
  .choices { display: flex; flex-wrap: wrap; gap: 6px; }
  button { min-height: 32px; max-width: 100%; padding: 0 12px; border: 1px solid var(--border); border-radius: 8px; font-size: 0.93rem; overflow-wrap: anywhere; text-align: left; }
  @media (hover: hover) {
    button:hover { border-color: var(--text-sub); }
  }
  .on { border-color: var(--text); box-shadow: inset 0 0 0 0.5px var(--text); font-weight: 600; }
  .on.c0 { background: var(--tag0); }
  .on.c1 { background: var(--tag1); }
  .on.c2 { background: var(--tag2); }
  .on.c3 { background: var(--tag3); }
  .on.c4 { background: var(--tag4); }
  .on.c5 { background: var(--tag5); }
  @media (pointer: coarse), (max-width: 1023.98px) {
    button { min-height: 44px; padding: 0 16px; }
  }
</style>
