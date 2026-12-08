<script lang="ts">
  import { titleOf, type PageName } from '../lib/page';
  import { router } from '../stores/route.svelte';
  import Button from '../ui/Button.svelte';
  import Modal from '../ui/Modal.svelte';

  /** 지우려는 페이지를 참조하는 페이지 */
  let { list, onclosed }: { list: readonly PageName[]; onclosed: () => void } = $props();

  let modal: Modal | undefined = $state();
  let next: string | null = null;

  function closed(): void {
    const id = next;
    onclosed();
    if (id !== null) router.go({ name: 'page', id });
  }

  function open(id: string): void {
    next = id;
    modal?.close();
  }
</script>

<!-- 닫기가 히스토리 한 칸을 되돌리므로 다 닫힌 뒤에 옮겨 간다 -->
<Modal bind:this={modal} label="지울 수 없는 페이지" onclosed={closed}>
  <h3 class="disp">아직 지울 수 없어요</h3>
  <p class="sub">이 페이지나 안쪽 페이지를 참조하는 곳이 있어요. 참조를 먼저 지워 주세요.</p>
  <ul>
    {#each list as p (p.id)}
      <li><button type="button" onclick={() => open(p.id)}>{titleOf(p)}</button></li>
    {/each}
  </ul>
  <div class="row"><Button variant="primary" onclick={() => modal?.close()}>닫기</Button></div>
</Modal>

<style>
  h3 { font-size: 22px; }
  p { margin-top: 6px; }
  ul { margin: 14px 0 0; max-height: 240px; overflow-y: auto; }
  li button { width: 100%; min-height: var(--tap); padding: 0 10px; border-radius: var(--r); text-align: left; }
  @media (hover: hover) {
    li button:hover { background: var(--sel); }
  }
  .row { display: flex; justify-content: flex-end; margin-top: 18px; }
</style>
