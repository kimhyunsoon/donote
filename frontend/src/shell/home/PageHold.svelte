<script lang="ts">
  import { tick } from 'svelte';
  import PagePicker from '../../edit/PagePicker.svelte';
  import { emojiOf } from '../../icons/emoji';
  import type { Press } from '../../lib/hold';
  import { titleOf, type PageName } from '../../lib/page';
  import { pageActions } from '../../stores/page-actions.svelte';
  import { router } from '../../stores/route.svelte';
  import { toast } from '../../stores/toast.svelte';
  import IconPicker from '../../ui/IconPicker.svelte';
  import Menu from '../../ui/Menu.svelte';
  import Popover from '../../ui/Popover.svelte';
  import TextField from '../../ui/TextField.svelte';

  // 홈에서 페이지를 꾹 누르면 누른 자리에 뜨는 메뉴와 그 메뉴에서 여는 것
  interface Props {
    press: Press<string>;
    onclose: () => void;
  }
  let { press, onclose }: Props = $props();

  let step = $state<'menu' | 'move' | 'name' | 'icon'>('menu');
  // svelte-ignore state_referenced_locally
  const id = press.what;
  const node = $derived(pageActions.node(id));
  let draft = $state('');
  let input: HTMLInputElement | undefined = $state();

  async function pick(what: string): Promise<void> {
    if (what === 'open') {
      onclose();
      router.go({ name: 'page', id });
    } else if (what === 'remove') {
      onclose();
      void pageActions.remove(id);
    } else if (what === 'name') {
      draft = node?.title ?? '';
      step = 'name';
      await tick();
      input?.focus();
      input?.select();
    } else if (what === 'move' || what === 'icon') step = what;
  }

  async function send(to: PageName): Promise<void> {
    onclose();
    if (await pageActions.move(id, to.id)) toast.show(`${titleOf(to)} 로 옮겼어요.`, 5000, { label: '열기', run: () => router.go({ name: 'page', id: to.id }) });
  }

  function save(e: SubmitEvent): void {
    e.preventDefault();
    const name = draft.trim();
    onclose();
    if (node && name !== node.title) void pageActions.rename(id, name);
  }
</script>

{#if step === 'menu'}
  <Popover label="페이지 메뉴" anchor={press.el} point={press.point} loose mark={press.el} width={240} {onclose}>
    <Menu
      label="페이지 메뉴"
      focus
      items={[
        { id: 'open', label: '열기', icon: 'arrow-square-out' },
        { id: 'move', label: '다른 페이지로 옮기기', icon: 'arrow-bend-up-right' },
        { id: 'name', label: '이름 바꾸기', icon: 'pencil-simple' },
        { id: 'icon', label: '아이콘 바꾸기', icon: 'smiley' },
        { id: 'remove', label: '지우기', icon: 'trash', danger: true },
      ]}
      onpick={(what) => void pick(what)}
      {onclose}
    />
  </Popover>
{:else if step === 'move'}
  <PagePicker label="넣을 페이지" anchor={press.el} point={press.point} loose mark={press.el} without={[id]} onpick={(to) => void send(to)} {onclose} />
{:else if step === 'name'}
  <Popover label="이름 바꾸기" anchor={press.el} point={press.point} loose mark={press.el} width={300} {onclose}>
    <form class="pad" onsubmit={save}>
      <TextField label="페이지 이름" placeholder="제목 없음" maxlength={200} enterkeyhint="done" bind:el={input} bind:value={draft} />
    </form>
  </Popover>
{:else if step === 'icon' && node}
  <Popover label="페이지 아이콘" anchor={press.el} point={press.point} loose mark={press.el} width={400} {onclose}>
    <div class="pad"><IconPicker value={emojiOf(node.icon) ?? undefined} onpick={(i) => void pageActions.setIcon(id, i)} /></div>
  </Popover>
{/if}

<style>
  .pad { padding: 6px; }
</style>
