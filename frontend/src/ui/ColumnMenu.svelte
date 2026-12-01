<script lang="ts">
  import { untrack } from 'svelte';
  import { COLUMN_TYPES, type ColumnType } from '../lib/columns';
  import type { MenuItem } from '../lib/menu';
  import Menu from './Menu.svelte';

  interface Props {
    type: ColumnType;
    name: string;
    /** 표 전체의 정렬 가운데 이 열의 것 */
    sort?: 'asc' | 'desc' | null;
    onrename: (name: string) => void;
    onpick: (id: string) => void;
  }
  let { type, name, sort = null, onrename, onpick }: Props = $props();

  const info = $derived(COLUMN_TYPES[type]);
  const items = $derived<MenuItem[]>([
    { id: 'asc', label: info.sort[0], checked: sort === 'asc' },
    { id: 'desc', label: info.sort[1], checked: sort === 'desc' },
    ...(info.filter ? [{ id: 'filter', label: '필터' }] : []),
    ...(type === 'kind' ? [{ id: 'kinds', label: '구분 목록 고치기' }] : []),
    { id: 'add', label: '오른쪽에 열 추가' },
    { id: 'remove', label: '열 지우기', danger: true },
  ]);

  let draft = $state(untrack(() => name));

  function commit(): void {
    const next = draft.trim();
    if (next === '') draft = name;
    else if (next !== name) onrename(next);
  }
</script>

<label class="alias">
  <span class="sub">별칭</span>
  <input
    bind:value={draft}
    aria-label="열 별칭"
    maxlength="40"
    onblur={commit}
    onkeydown={(e) => e.key === 'Enter' && !e.isComposing && e.currentTarget.blur()}
  />
</label>
<Menu label="열 메뉴" {items} {onpick} />

<style>
  .alias { display: flex; align-items: center; gap: 12px; min-height: var(--tap); padding: 0 10px; border-radius: var(--r); font-size: var(--fs-menu); }
  .alias:focus-within { background: var(--sel); }
  input { flex: 1; min-width: 0; padding: 0; border: 0; background: none; outline: none; text-align: right; font-size: inherit; }
  @media (pointer: coarse) {
    input { font-size: 16px; }
  }
</style>
