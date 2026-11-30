<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import type { Uploaded } from '../lib/upload';
  import { toast } from '../stores/toast.svelte';
  import FileChip from './FileChip.svelte';

  let list = $state.raw<Uploaded[] | null>(null);
  let error = $state('');
  let asking = $state<string | null>(null);

  async function load(): Promise<void> {
    error = '';
    try {
      list = (await api<{ files: Uploaded[] }>('/api/files/unused')).files;
    } catch (e) {
      error = e instanceof ApiError ? e.message : '파일을 불러오지 못했어요';
    }
  }

  async function remove(f: Uploaded): Promise<void> {
    const before = list;
    asking = null;
    list = list?.filter((x) => x.id !== f.id) ?? null;
    try {
      await api(`/api/files/${encodeURIComponent(f.id)}`, { method: 'DELETE' });
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) toast.show('그사이 문서에서 쓰기 시작한 파일이에요');
      else if (!(e instanceof ApiError && e.status === 404)) {
        list = before;
        toast.show(e instanceof ApiError ? e.message : '지우지 못했어요');
        return;
      }
      await load();
    }
  }

  onMount(() => void load());
</script>

<section>
  <h2>안 쓰는 파일</h2>
  {#if error}
    <p class="sub">{error}</p>
    <button class="btn-line" onclick={() => void load()}>다시 시도</button>
  {:else if list?.length === 0}
    <p class="sub">어느 문서도 쓰지 않는 파일이 없어요</p>
  {:else if list}
    <p class="sub">지금은 어느 문서에도 없는 파일이에요. 예전 내용으로 되돌리면 다시 쓰일 수 있어요</p>
    <ul>
      {#each list as f (f.id)}
        <li>
          <div class="one"><FileChip id={f.id} file={f} /></div>
          {#if asking === f.id}
            <div class="ask">
              <span>지우면 되돌릴 수 없어요</span>
              <button class="btn-line danger" onclick={() => void remove(f)}>지우기</button>
              <button class="btn-line" onclick={() => (asking = null)}>취소</button>
            </div>
          {:else}
            <button class="btn-line" aria-label="{f.name} 지우기" onclick={() => (asking = f.id)}>지우기</button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section { padding-top: 20px; }
  h2 { font-size: 1.07rem; margin-bottom: 4px; }
  .sub { font-size: 0.93rem; }
  section > .btn-line { margin-top: 10px; }
  li { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; padding: 8px 0; border-bottom: 1px solid var(--border); }
  .one { flex: 1 1 180px; min-width: 0; }
  .ask { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 8px; }
  .ask span { font-size: 0.93rem; }
  .danger { color: var(--danger); }
</style>
