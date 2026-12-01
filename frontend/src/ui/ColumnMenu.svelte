<script lang="ts">
  import { untrack } from 'svelte';
  import { COLUMN_TYPES, type ColumnType } from '../lib/columns';
  import type { MenuItem } from '../lib/menu';
  import Menu from './Menu.svelte';

  interface Props {
    type: ColumnType;
    name: string;
    /** 별칭을 지우면 보이는 이름 */
    auto?: string;
    /** 표 전체의 정렬 가운데 이 열의 것 */
    sort?: 'asc' | 'desc' | null;
    focus?: boolean;
    /** 왼쪽과 오른쪽에 다른 열이 있는지 */
    left?: boolean;
    right?: boolean;
    /** 지울 수 있는지 */
    removable?: boolean;
    onrename: (name: string) => void;
    onpick: (id: string) => void;
    onclose?: () => void;
  }
  let { type, name, auto = name, sort = null, focus = false, left = false, right = false, removable = true, onrename, onpick, onclose }: Props = $props();

  const info = $derived(COLUMN_TYPES[type]);
  const items = $derived<MenuItem[]>([
    { id: 'asc', label: info.sort[0], checked: sort === 'asc' },
    { id: 'desc', label: info.sort[1], checked: sort === 'desc' },
    ...(info.filter ? [{ id: 'filter', label: '필터' }] : []),
    ...(type === 'kind' ? [{ id: 'kinds', label: '구분 목록 고치기' }] : []),
    ...(left ? [{ id: 'left', label: '왼쪽으로 옮기기', key: 'Alt ←' }] : []),
    ...(right ? [{ id: 'right', label: '오른쪽으로 옮기기', key: 'Alt →' }] : []),
    { id: 'add', label: '오른쪽에 열 추가' },
    ...(removable ? [{ id: 'remove', label: '열 지우기', danger: true }] : []),
  ]);

  let draft = $state(untrack(() => name));

  function commit(): void {
    const next = draft.trim();
    if (next === '') draft = auto;
    if (draft.trim() !== name) onrename(draft.trim());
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
<Menu label="열 메뉴" {items} {focus} {onpick} {onclose} />

<style>
  .alias { display: flex; align-items: center; gap: 12px; min-height: var(--tap); padding: 0 10px; border-radius: var(--r); font-size: var(--fs-menu); }
  .alias:focus-within { background: var(--sel); }
  input { flex: 1; min-width: 0; padding: 0; border: 0; background: none; outline: none; text-align: right; font-size: inherit; }
  @media (pointer: coarse) {
    input { font-size: 16px; }
  }
</style>
