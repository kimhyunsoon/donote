<script lang="ts">
  import type { Nodes } from 'mdast';
  import { fileIn } from '../lib/doc';
  import { textOf, type MdContext } from '../lib/markdown';
  import { targetOf } from '../lib/target';
  import CheckBox from './CheckBox.svelte';
  import CheckMark from './CheckMark.svelte';
  import DocLink from './DocLink.svelte';
  import FileChip from './FileChip.svelte';
  import FileImage from './FileImage.svelte';
  import MdNode from './MdNode.svelte';
  import WebLink from './WebLink.svelte';

  interface Props {
    node: Nodes;
    context: MdContext;
    /** 빈 줄 없는 목록의 문단은 줄로만 보인다 */
    tight?: boolean;
    /** 링크 안이면 그 안에 다른 링크를 두지 않는다 */
    linked?: boolean;
  }
  let { node, context, tight = false, linked = false }: Props = $props();

  // 공백을 그대로 두어야 하는 글이라 자식 사이에 줄바꿈을 넣지 않는다
  const url = $derived(
    node.type === 'link' || node.type === 'image'
      ? node.url
      : node.type === 'linkReference' || node.type === 'imageReference'
        ? (context.definitions.get(node.identifier) ?? '')
        : '',
  );
  const target = $derived(targetOf(url));
  const file = $derived(target.type === 'file' ? fileIn(context.files, target.id).meta : undefined);
</script>

{#snippet children(tight = false, inLink = linked)}{#if 'children' in node}{#each node.children as c, i (i)}<MdNode node={c} {context} {tight} linked={inLink} />{/each}{/if}{/snippet}

{#if node.type === 'text'}{node.value}{:else if node.type === 'paragraph'}{#if tight}<span class="line">{@render children()}</span>{:else}<p class="line">{@render children()}</p>{/if}{:else if node.type === 'heading'}<svelte:element this={`h${node.depth}`}>{@render children()}</svelte:element>{:else if node.type === 'strong'}<strong>{@render children()}</strong>{:else if node.type === 'emphasis'}<em>{@render children()}</em>{:else if node.type === 'inlineCode'}<code>{node.value}</code>{:else if node.type === 'break'}<br />{:else if node.type === 'thematicBreak'}<hr />{:else if node.type === 'blockquote'}<blockquote>{@render children()}</blockquote>{:else if node.type === 'code'}<pre><code>{node.value}</code></pre>{:else if node.type === 'html'}<span class="raw">{node.value}</span>{:else if node.type === 'list'}{#if node.ordered}<ol start={node.start ?? 1}>{#each node.children as c, i (i)}<MdNode node={c} {context} tight={!node.spread && !c.spread} />{/each}</ol>{:else}<ul>{#each node.children as c, i (i)}<MdNode node={c} {context} tight={!node.spread && !c.spread} />{/each}</ul>{/if}{:else if node.type === 'listItem'}{#if typeof node.checked === 'boolean'}<li class="task" class:done={node.checked}><span class="box">{#if context.check}<CheckBox checked={node.checked} label={textOf(node)} onset={(v) => context.check?.(node.position?.start.line ?? 0, v)} />{:else}<CheckMark checked={node.checked} />{/if}</span><div class="rest">{@render children(tight)}</div></li>{:else}<li>{@render children(tight)}</li>{/if}{:else if node.type === 'table'}<div class="table"><table><thead>{#each node.children.slice(0, 1) as row, r (r)}<tr>{#each row.children as cell, i (i)}<th class={node.align?.[i] ?? ''}><MdNode node={cell} {context} /></th>{/each}</tr>{/each}</thead><tbody>{#each node.children.slice(1) as row, r (r)}<tr>{#each row.children as cell, i (i)}<td class={node.align?.[i] ?? ''}><MdNode node={cell} {context} /></td>{/each}</tr>{/each}</tbody></table></div>{:else if node.type === 'link' || node.type === 'linkReference'}{#if target.type === 'doc'}<DocLink path={target.path}>{@render children(false, true)}</DocLink>{:else if target.type === 'web'}<WebLink url={target.url}>{@render children(false, true)}</WebLink>{:else if target.type === 'file'}<FileChip id={target.id} {file} {linked} />{:else}{@render children()}{/if}{:else if node.type === 'image' || node.type === 'imageReference'}{#if target.type === 'file'}<FileImage id={target.id} {file} alt={node.alt ?? ''} {linked} />{:else if target.type === 'web' && linked}{node.alt || '외부 이미지'}{:else if target.type === 'web'}<WebLink url={target.url}>{node.alt || '외부 이미지'}</WebLink>{:else}{node.alt ?? ''}{/if}{:else if 'children' in node}{@render children()}{/if}
