<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { fileUrl, isImage, sizeLabel, type StoredFile } from '../lib/files';
  import { filterItems, type MenuItem } from '../lib/menu';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import TextField from '../ui/TextField.svelte';

  interface Props {
    anchor: HTMLElement;
    onpick: (file: StoredFile) => void;
    onclose: () => void;
  }
  let { anchor, onpick, onclose }: Props = $props();

  const label = '참조할 파일';

  let query = $state('');
  let menu: Menu | undefined = $state();
  let input: HTMLInputElement | undefined = $state();
  let files = $state.raw<StoredFile[] | null>(null);
  let error = $state('');

  const items = $derived(
    filterItems(
      (files ?? []).map(
        (f): MenuItem => ({
          id: f.id,
          label: f.name,
          icon: f.mime === 'application/pdf' ? 'file-pdf' : 'file',
          end: sizeLabel(f.size),
          ...(isImage(f) && { image: fileUrl(f.id) }),
        }),
      ),
      query,
    ),
  );

  onMount(() => {
    void tick().then(() => input?.focus());
    api<{ files: StoredFile[] }>('/api/files').then(
      (r) => (files = r.files),
      (e: unknown) => (error = e instanceof ApiError ? e.message : '파일을 불러오지 못했어요.'),
    );
  });

  function pick(id: string): void {
    const found = files?.find((f) => f.id === id);
    if (found) onpick(found);
  }
</script>

<Popover {label} {anchor} width={420} {onclose}>
  <TextField label="파일 이름" icon="magnifying-glass" bind:el={input} bind:value={query} onkeydown={(e) => menu?.handleKey(e)} />
  <div class="list"><Menu bind:this={menu} {label} {items} empty={error || (files === null ? '불러오는 중' : files.length === 0 ? '올린 파일이 없어요.' : '찾는 파일이 없어요.')} onpick={pick} {onclose} /></div>
</Popover>

<style>
  .list { max-height: 320px; margin-top: 8px; overflow-y: auto; }
  .list :global(.name) { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
