<script lang="ts">
  import { newId } from '../lib/blocks';
  import { kindsIn, own } from '../lib/page';
  import { confirm } from '../stores/confirm.svelte';
  import type { Editor } from '../stores/editor.svelte';
  import type { Kind } from '../lib/kinds';
  import KindEditor from '../ui/KindEditor.svelte';

  let { editor, table, col }: { editor: Editor; table: string; col: string } = $props();

  const kinds = $derived(own(editor.tables, table)?.cols.find((c) => c.id === col)?.kinds ?? []);

  async function remove(k: Kind): Promise<void> {
    const rows = own(editor.tables, table)?.rows ?? [];
    const used = rows.filter((r) => own(r, col) === k.id).length;
    const yes = used === 0 || (await confirm.ask({ title: '이 구분을 지울까요?', detail: `${k.name} 구분인 칸 ${used}개가 비워져요.`, action: '지우기', danger: true }));
    if (yes) editor.setKinds(table, col, kinds.filter((x) => x.id !== k.id));
  }
</script>

<KindEditor {kinds} all={kindsIn(own(editor.tables, table))} onchange={(next) => editor.setKinds(table, col, next)} onremove={(k) => void remove(k)} newId={() => newId('k')} />
