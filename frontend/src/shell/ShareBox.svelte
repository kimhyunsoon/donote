<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { unfold } from '../lib/motion';
  import { shareHref } from '../lib/share';
  import { toast } from '../stores/toast.svelte';
  import Button from '../ui/Button.svelte';
  import Toggle from '../ui/Toggle.svelte';

  // 페이지 메뉴의 공유. 켜면 로그인 없이 읽는 주소가 생기고 끄면 그 주소는 닫힌다. 하위 페이지까지 열지도 고른다
  let { id }: { id: string } = $props();

  interface State {
    token: string | null;
    deep: boolean;
  }

  let token = $state<string | null | undefined>(undefined);
  let deep = $state(false);
  let busy = $state(false);
  let field: HTMLInputElement | undefined = $state();

  const url = $derived(token ? shareHref(token) : '');

  /** 켜고 끌 때만 주소 칸이 펴지고 접힌다. 열 때 이미 켜져 있으면 그대로 보인다 */
  let toggled = false;
  const grow = (node: Element) => (toggled ? unfold(node) : { duration: 0 });

  onMount(async () => {
    try {
      ({ token, deep } = await api<State>(`/api/pages/${id}/share`));
    } catch (e) {
      toast.show(e instanceof ApiError ? e.message : '공유 상태를 불러오지 못했어요.');
    }
  });

  async function set(change: { on: boolean } | { deep: boolean }): Promise<void> {
    busy = true;
    if ('on' in change) toggled = true;
    try {
      ({ token, deep } = await api<State>(`/api/pages/${id}/share`, { method: 'POST', body: JSON.stringify(change) }));
    } catch (e) {
      toast.show(e instanceof ApiError ? e.message : '바꾸지 못했어요.');
    } finally {
      busy = false;
    }
  }

  async function copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(url);
      toast.show('주소를 복사했어요.');
    } catch {
      field?.select();
      toast.show('복사하지 못했어요. 주소를 골라 복사해 주세요.');
    }
  }
</script>

<div class="box">
  <div class="row">
    <div class="grow">
      <div class="label">공유 주소</div>
      <p class="sub small">{token ? '이 주소를 아는 사람은 로그인하지 않아도 이 페이지를 읽을 수 있어요.' : '켜면 로그인하지 않아도 이 페이지를 읽는 주소가 생겨요.'}</p>
    </div>
    <Toggle label="공유 켜기" checked={!!token} disabled={busy || token === undefined} onchange={(on) => void set({ on })} />
  </div>
  {#if token}
    <div class="on" transition:grow>
      <div class="addr">
        <input bind:this={field} readonly value={url} aria-label="공유 주소" onfocus={(e) => e.currentTarget.select()} />
        <Button onclick={() => void copy()}>복사</Button>
      </div>
      <p class="sub small">끄면 이 주소는 열리지 않고, 다시 켜면 새 주소가 생겨요.</p>
      <div class="row">
        <div class="grow">
          <div class="label">하위 페이지 함께 공유</div>
          <p class="sub small">{deep ? '이 페이지 아래의 페이지도 같은 주소에서 열어 읽을 수 있어요.' : '켜면 이 페이지 아래의 페이지도 같은 주소에서 열 수 있어요.'}</p>
        </div>
        <Toggle label="하위 페이지 함께 공유" checked={deep} disabled={busy} onchange={(on) => void set({ deep: on })} />
      </div>
    </div>
  {/if}
</div>

<style>
  .box { display: flex; flex-direction: column; gap: 10px; padding: 14px 16px; }
  .row { display: flex; align-items: center; gap: 14px; }
  .grow { flex: 1; min-width: 0; }
  .label { font-weight: 500; }
  .small { font-size: var(--fs-small); }
  .on { display: flex; flex-direction: column; gap: 10px; }
  .on .row { margin-top: 6px; }
  .addr { display: flex; gap: 8px; }
  input { flex: 1; min-width: 0; min-height: var(--tap); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); font-size: var(--fs-small); }
  input:focus-visible { outline: 2px solid var(--focus); outline-offset: -1px; }
</style>
