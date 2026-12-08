<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { filterItems, type MenuItem } from '../lib/menu';
  import { iconOf, titleOf, type PageName, type PageNode } from '../lib/page';
  import { library } from '../stores/library.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import TextField from '../ui/TextField.svelte';

  interface Props {
    label: string;
    anchor: HTMLElement;
    /** 있으면 칸 대신 이 자리에 붙는다 */
    point?: () => DOMRect;
    /** 꾹 눌러 연 것. 붙은 칸을 눌러도 닫힌다 */
    loose?: boolean;
    /** 꾹 누른 범위. 닫히면 칠한 것을 지운다 */
    mark?: HTMLElement;
    /** 고를 수 없는 페이지. 그 안쪽 페이지도 고를 수 없다 */
    without?: readonly string[];
    /** 고를 수 없는 페이지 하나 */
    except?: string;
    onpick: (page: PageName) => void;
    /** 있으면 맨 위도 고를 수 있다 */
    ontop?: () => void;
    onclose: () => void;
  }
  let { label, anchor, point, loose = false, mark, without, except, onpick, ontop, onclose }: Props = $props();

  const TOP = 'top';

  let query = $state('');
  let menu: Menu | undefined = $state();
  let input: HTMLInputElement | undefined = $state();

  function list(nodes: readonly PageNode[], path: string[]): { node: PageNode; item: MenuItem }[] {
    return nodes
      .filter((n) => !without?.includes(n.id))
      .flatMap((n) => {
        const item = { id: n.id, label: titleOf(n), emoji: iconOf(n), under: path.join(' / ') };
        const rest = list(n.children, [...path, titleOf(n)]);
        return n.broken || n.id === except ? rest : [{ node: n, item }, ...rest];
      });
  }

  const all = $derived(list(library.tree.nodes, []));
  const items = $derived(filterItems([...(ontop ? [{ id: TOP, label: '맨 위', icon: 'arrow-up' as const, words: ['top'] }] : []), ...all.map((a) => a.item)], query));

  onMount(() => {
    void library.load();
    void tick().then(() => input?.focus());
  });

  function pick(id: string): void {
    if (id === TOP) {
      ontop?.();
      return;
    }
    const found = all.find((a) => a.node.id === id)?.node;
    if (found) onpick({ id: found.id, title: found.title, icon: found.icon });
  }
</script>

<Popover {label} {anchor} {point} {loose} {mark} width={360} {onclose}>
  <TextField {label} icon="magnifying-glass" bind:el={input} bind:value={query} onkeydown={(e) => menu?.handleKey(e)} />
  <div class="list"><Menu bind:this={menu} {label} {items} empty="찾는 페이지가 없어요." onpick={pick} {onclose} /></div>
</Popover>

<style>
  .list { max-height: 320px; margin-top: 8px; overflow-y: auto; }
</style>
