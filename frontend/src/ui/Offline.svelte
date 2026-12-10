<script lang="ts">
  import Button from './Button.svelte';
  import Logo from './Logo.svelte';

  interface Props {
    /** 기기가 인터넷에 이어져 있지 않은지. 아니면 서버에 닿지 않은 것 */
    network?: boolean;
    busy?: boolean;
    onretry: () => void;
  }
  let { network = true, busy = false, onretry }: Props = $props();
</script>

<div class="offline" role="alert">
  <Logo size={48} word={false} />
  <h2 class="disp">{network ? '인터넷에 연결되어 있지 않아요.' : '서버에 연결할 수 없어요.'}</h2>
  <p class="sub">연결되면 이어서 열려요.</p>
  <Button variant="primary" disabled={busy} onclick={onretry}>다시 연결</Button>
</div>

<style>
  .offline { display: flex; flex-direction: column; align-items: center; text-align: center; }
  h2 { font-size: 22px; margin-top: 10px; }
  p { margin: 4px 0 16px; }
</style>
