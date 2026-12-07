<script lang="ts">
  import { tick, untrack } from 'svelte';
  import * as dom from '../edit/dom';
  import FilePicker from '../edit/FilePicker.svelte';
  import Line from '../edit/Line.svelte';
  import PagePicker from '../edit/PagePicker.svelte';
  import { REQUEST_ITEMS } from '../lib/block-menu';
  import type { StoredFile } from '../lib/files';
  import { sortOut, type Incoming } from '../lib/incoming';
  import { filterItems } from '../lib/menu';
  import type { PageName } from '../lib/page';
  import { follow, lengthOf, splice, textOf } from '../lib/pieces';
  import { pickFiles } from '../lib/upload';
  import { ask } from '../stores/ask.svelte';
  import { toast } from '../stores/toast.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';

  interface Props {
    placeholder: string;
    /** 열릴 때 커서를 둘지 */
    focus?: boolean;
    onsend: () => void;
    onescape?: () => void;
  }
  let { placeholder, focus = false, onsend, onescape }: Props = $props();

  let line: Line | undefined = $state();
  let lineEl: HTMLElement | undefined = $state();
  let root: HTMLElement | undefined = $state();
  const anchor = $derived(root?.closest<HTMLElement>('[data-anchor]') ?? root);
  let menu: Menu | undefined = $state();
  let slash = $state.raw<{ at: number; query: string } | null>(null);
  let open = $state.raw<{ what: 'ref' | 'file'; at: number; text: string } | null>(null);
  let caret = 0;

  const items = $derived(slash ? filterItems(REQUEST_ITEMS, slash.query) : []);

  // 이어 쓰기를 고르면 그때마다 초점을 둔다. 연 뒤에 고른 것만 본다
  const seen = untrack(() => ask.wanted);
  $effect(() => {
    const n = ask.wanted;
    if (n > seen || focus) untrack(() => void tick().then(() => line?.focus(-1)));
  });

  function textNow(): string {
    return textOf(lineEl ? dom.read(lineEl) : ask.c);
  }

  // 폰의 자판은 글자마다 조합으로 넣기도 해서 커서 앞의 글만 보고 연다
  function onmoved(n: number): void {
    caret = n;
    const text = textNow();
    if (slash === null) {
      if (text[n - 1] === '/' && (n === 1 || /\s/.test(text[n - 2] ?? '')) && open === null) slash = { at: n - 1, query: '' };
      return;
    }
    const typed = text.slice(slash.at, n);
    const query = typed.slice(1);
    if (!typed.startsWith('/') || query.includes('\n') || query.startsWith(' ') || (query.endsWith(' ') && filterItems(REQUEST_ITEMS, query).length === 0)) slash = null;
    else if (query !== slash.query) slash = { ...slash, query };
  }

  function onkey(e: KeyboardEvent): void {
    if (slash && menu?.handleKey(e)) return;
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) onsend();
    else if (e.key === 'Escape' && onescape) onescape();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function pick(what: string): void {
    const s = slash;
    slash = null;
    if (!s) return;
    ask.set(splice(ask.c, s.at, s.at + 1 + s.query.length));
    if (what === 'upload') void choose(s.at);
    else open = { what: what === 'pageref' ? 'ref' : 'file', at: s.at, text: textOf(ask.c) };
  }

  async function back(at: number): Promise<void> {
    await tick();
    line?.focus(at);
  }

  const placeOf = (o: { at: number; text: string }): number => follow(o.text, textOf(ask.c), o.at);

  async function choose(at: number): Promise<void> {
    const from = { at, text: textNow() };
    addFiles({ files: await pickFiles(), folders: [] }, placeOf(from));
  }

  function addFiles(got: Incoming, at: number): void {
    const { files, why } = sortOut(got);
    if (why !== '') toast.show(why, 6000);
    void back(files.length > 0 ? ask.attach(Math.min(at, lengthOf(ask.c)), files) : at);
  }

  function pickRef(page: PageName): void {
    const o = open;
    open = null;
    if (o) void back(ask.addPage(placeOf(o), page));
  }

  function pickFile(file: StoredFile): void {
    const o = open;
    open = null;
    if (o) void back(ask.addFile(placeOf(o), file));
  }

  function close(): void {
    const o = open;
    open = null;
    if (o) void back(placeOf(o));
  }
</script>

<div class="field" bind:this={root}>
  <Line
    bind:this={line}
    bind:el={lineEl}
    page={ask.names}
    pieces={ask.c}
    breaks
    links={false}
    label="요청"
    {placeholder}
    onchange={(c) => ask.set(c)}
    {onkey}
    onenter={(at) => line?.insert(at, ['\n'])}
    {onmoved}
    onfiles={(got) => addFiles(got, caret)}
  />
</div>

{#if slash && anchor}
  <Popover label="넣을 것" {anchor} focus={false} width={300} onclose={() => (slash = null)}>
    <Menu bind:this={menu} label="넣을 것" {items} empty="찾는 것이 없어요." onpick={pick} onclose={() => (slash = null)} />
  </Popover>
{:else if open?.what === 'ref' && anchor}
  <PagePicker label="참조할 페이지" {anchor} onpick={pickRef} onclose={close} />
{:else if open?.what === 'file' && anchor}
  <FilePicker {anchor} onpick={pickFile} onclose={close} />
{/if}

<style>
  .field { min-width: 0; }
</style>
