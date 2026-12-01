<script lang="ts">
  import { autoName, COLUMN_TYPES, type ColumnType } from '../lib/columns';
  import Menu from './Menu.svelte';

  interface Props {
    /** 이미 있는 열의 이름 */
    used: readonly string[];
    focus?: boolean;
    onpick: (type: ColumnType, name: string) => void;
    onclose?: () => void;
  }
  let { used, focus = false, onpick, onclose }: Props = $props();

  const types = Object.keys(COLUMN_TYPES) as ColumnType[];
  const items = $derived(
    types.map((t) => {
      const name = autoName(t, used);
      return { id: t, label: COLUMN_TYPES[t].label, icon: COLUMN_TYPES[t].icon, end: name === COLUMN_TYPES[t].label ? undefined : name };
    }),
  );
</script>

<Menu label="열 종류" cap="열 종류" {items} {focus} {onclose} onpick={(id) => onpick(id as ColumnType, autoName(id as ColumnType, used))} />
