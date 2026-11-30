<script lang="ts">
  import { onDestroy } from 'svelte';
  import { uploadAll, type Uploaded } from '../lib/upload';
  import Icon from '../parts/Icon.svelte';
  import Sheet from './Sheet.svelte';

  interface Props {
    title: string;
    onuploaded: (files: Uploaded[]) => void;
    onclosed: () => void;
  }
  let { title, onuploaded, onclosed }: Props = $props();

  let sheet: Sheet | undefined = $state();
  let names = $state.raw<string[]>([]);
  const stop = new AbortController();

  // 올리는 중에 시트를 닫으면 그만둔다
  onDestroy(() => stop.abort());

  async function send(e: Event & { currentTarget: HTMLInputElement }): Promise<void> {
    const files = [...(e.currentTarget.files ?? [])];
    e.currentTarget.value = '';
    if (files.length === 0) return;
    names = files.map((f) => f.name);
    const list = await uploadAll(files, stop.signal);
    names = [];
    if (stop.signal.aborted || list.length === 0) return;
    onuploaded(list);
    sheet?.close();
  }

  function closing(): void {
    stop.abort();
    onclosed();
  }
</script>

<Sheet bind:this={sheet} {title} onclosed={closing}>
  {#if names.length > 0}
    <p class="busy" role="status">올리는 중이에요</p>
    <ul>{#each names as n, i (i)}<li><Icon name="file" size={16} /><span>{n}</span></li>{/each}</ul>
    <button class="btn-line wide" onclick={() => sheet?.close()}>그만두기</button>
  {:else}
    <!-- 이미지 형식을 정해 두면 아이폰이 사진을 여기서 볼 수 있는 형식으로 바꿔 준다 -->
    <label class="pick"><Icon name="camera" /><span>사진 찍기</span><input type="file" accept="image/jpeg" capture="environment" onchange={send} /></label>
    <label class="pick"><Icon name="image" /><span>사진 고르기</span><input type="file" accept="image/jpeg,image/png,image/webp,image/gif" multiple onchange={send} /></label>
    <label class="pick"><Icon name="file" /><span>파일 고르기</span><input type="file" multiple onchange={send} /></label>
    <p class="sub">하나에 20MB 까지 올릴 수 있어요</p>
  {/if}
</Sheet>

<style>
  .pick { display: flex; align-items: center; gap: 12px; min-height: 52px; padding: 0 4px; border-radius: 10px; cursor: pointer; }
  .pick:active { background: var(--hover); }
  .pick:focus-within { outline: 2px solid var(--focus); outline-offset: -2px; }
  /* 화면에는 없지만 키보드와 화면 낭독기로 고를 수 있다 */
  input { position: absolute; width: 1px; height: 1px; opacity: 0; pointer-events: none; }
  .sub { padding: 6px 4px; font-size: 0.87rem; }
  .busy { padding: 6px 4px; font-weight: 600; }
  li { display: flex; align-items: center; gap: 8px; min-height: 36px; padding: 0 4px; color: var(--text-sub); }
  li span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .wide { width: 100%; margin-top: 8px; }
</style>
