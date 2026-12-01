<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { newId } from '../lib/blocks';
  import { pickColor, type Kind } from '../lib/kinds';
  import { filterItems, type MenuItem } from '../lib/menu';
  import Menu from '../ui/Menu.svelte';
  import TextField from '../ui/TextField.svelte';

  interface Props {
    kinds: readonly Kind[];
    /** 같은 표의 모든 구분. 새 색은 이것과 겹치지 않게 고른다 */
    all: readonly Kind[];
    value: string | undefined;
    onpick: (id: string | undefined) => void;
    oncreate: (kind: Kind) => void;
    onmanage: () => void;
    onclose: () => void;
  }
  let { kinds, all, value, onpick, oncreate, onmanage, onclose }: Props = $props();

  const MAX_NAME = 40;

  let query = $state('');
  let menu: Menu | undefined = $state();
  let input: HTMLInputElement | undefined = $state();

  const name = $derived(query.trim());
  const items = $derived.by((): MenuItem[] => {
    const found = filterItems(kinds.map((k) => ({ id: k.id, label: k.name, color: k.color, checked: k.id === value })), query);
    if (name !== '' && !kinds.some((k) => k.name === name)) found.push({ id: 'new', label: `${name} 만들기`, icon: 'plus' });
    if (name === '' && value !== undefined) found.push({ id: 'none', label: '비우기', icon: 'x' });
    if (name === '') found.push({ id: 'manage', label: '구분 목록 고치기', icon: 'swatches' });
    return found;
  });

  onMount(() => void tick().then(() => input?.focus()));

  // 구분의 id 는 k_ 로 시작한다
  function pick(id: string): void {
    if (id === 'new') oncreate({ id: newId('k'), name, color: pickColor(all) });
    else if (id === 'manage') onmanage();
    else onpick(id === 'none' ? undefined : id);
  }
</script>

<TextField label="찾거나 새로 만들기" icon="tag" maxlength={MAX_NAME} bind:el={input} bind:value={query} onkeydown={(e) => menu?.handleKey(e)} />
<div class="list"><Menu bind:this={menu} label="구분" {items} onpick={pick} {onclose} /></div>

<style>
  .list { max-height: 320px; margin-top: 8px; overflow-y: auto; }
</style>
