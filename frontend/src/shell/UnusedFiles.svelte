<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import type { StoredFile } from '../lib/files';
  import FileChip from '../parts/FileChip.svelte';
  import { confirm } from '../stores/confirm.svelte';
  import { toast } from '../stores/toast.svelte';
  import Button from '../ui/Button.svelte';

  /** 앞에 다른 설정이 없으면 위 여백 없이. title 이 false 면 제목은 바깥에 있다 */
  let { first = false, title = true }: { first?: boolean; title?: boolean } = $props();

  let list = $state.raw<StoredFile[] | null>(null);
  let error = $state('');

  async function load(): Promise<void> {
    error = '';
    try {
      list = (await api<{ files: StoredFile[] }>('/api/files/unused')).files;
    } catch (e) {
      error = e instanceof ApiError ? e.message : '파일을 불러오지 못했어요.';
    }
  }

  async function remove(f: StoredFile): Promise<void> {
    if (!(await confirm.ask({ title: '이 파일을 지울까요?', detail: `${f.name} 을 지우면 되돌릴 수 없어요.`, action: '지우기', danger: true }))) return;
    const before = list;
    list = list?.filter((x) => x.id !== f.id) ?? null;
    try {
      await api(`/api/files/${encodeURIComponent(f.id)}`, { method: 'DELETE' });
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) toast.show('그사이 문서에서 쓰기 시작한 파일이에요.');
      else if (!(e instanceof ApiError && e.status === 404)) {
        list = before;
        toast.show(e instanceof ApiError ? e.message : '지우지 못했어요.');
        return;
      }
      await load();
    }
  }

  onMount(() => void load());
</script>

<section class:first>
  {#if title}<h2 class="disp">안 쓰는 파일</h2>{/if}
  {#if error}
    <p class="sub">{error}</p>
    <Button onclick={() => void load()}>다시 시도</Button>
  {:else if list?.length === 0}
    <p class="sub">어느 문서도 쓰지 않는 파일이 없어요.</p>
  {:else if list}
    <p class="sub">지금은 어느 문서에도 없는 파일이에요. 7일 동안 다시 쓰이지 않으면 저절로 지워져요.</p>
    <ul>
      {#each list as f (f.id)}
        <li>
          <div class="grow"><FileChip id={f.id} file={f} /></div>
          <Button small aria-label="{f.name} 지우기" onclick={() => void remove(f)}>지우기</Button>
        </li>
      {/each}
    </ul>
  {:else}
    <!-- 받는 동안에도 한 줄 자리를 두어, 이 칸을 품은 시트가 오르는 도중에 자라지 않게 한다 -->
    <p class="sub" aria-hidden="true">&nbsp;</p>
  {/if}
</section>

<style>
  section { padding-top: 36px; }
  .first { padding-top: 8px; }
  h2 { font-size: var(--fs-h2); margin-bottom: 4px; }
  p { margin-bottom: 10px; }
  li { display: flex; align-items: center; gap: 12px; min-height: 54px; border-top: 1px solid var(--line); }
</style>
