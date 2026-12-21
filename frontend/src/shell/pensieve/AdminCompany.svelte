<script lang="ts">
  import { explain } from '../../lib/admin';
  import { api } from '../../lib/api';
  import { company } from '../../lib/pensieve';
  import { session } from '../../stores/session.svelte';
  import { toast } from '../../stores/toast.svelte';
  import Button from '../../ui/Button.svelte';

  const NAME_MAX = 20;

  let name = $state(company());
  let busy = $state(false);
  const same = $derived(name.trim() === '' || name.trim() === company());

  async function save(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (busy || same) return;
    busy = true;
    try {
      session.company = name = (await api<{ name: string }>('/api/admin/company', { method: 'POST', body: JSON.stringify({ name }) })).name;
      toast.show('회사 이름을 바꿨어요.');
    } catch (e) {
      toast.show(explain(e));
    } finally {
      busy = false;
    }
  }
</script>

<form onsubmit={(e) => void save(e)}>
  <label for="company-name">회사 이름</label>
  <div class="row">
    <input id="company-name" bind:value={name} maxlength={NAME_MAX} autocomplete="off" spellcheck="false" aria-describedby="company-hint" />
    <Button type="submit" variant="primary" disabled={busy || same}>저장</Button>
  </div>
  <p id="company-hint" class="sub">모든 계정이 함께 읽는 기억에 이 이름이 붙어요. {NAME_MAX}자까지 적을 수 있어요.</p>
</form>

<style>
  form { max-width: 460px; }
  label { font-weight: 500; }
  .row { display: flex; gap: 8px; margin: 8px 0; }
  input { flex: 1; min-width: 0; min-height: var(--tap); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); }
  input:focus-visible { outline: 2px solid var(--focus); outline-offset: -1px; }
  p { font-size: var(--fs-small); }
</style>
