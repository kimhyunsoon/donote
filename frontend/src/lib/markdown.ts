import type { Nodes, Root } from 'mdast';
import { fromMarkdown } from 'mdast-util-from-markdown';
import { gfmTableFromMarkdown } from 'mdast-util-gfm-table';
import { gfmTaskListItemFromMarkdown } from 'mdast-util-gfm-task-list-item';
import { gfmTable } from 'micromark-extension-gfm-table';
import { gfmTaskListItem } from 'micromark-extension-gfm-task-list-item';

/** 나무로만 읽는다. HTML 문자열을 만들지 않으므로 raw HTML 은 글자로만 보인다 */
export function parseMarkdown(text: string): Root {
  return fromMarkdown(text, {
    extensions: [gfmTable(), gfmTaskListItem()],
    mdastExtensions: [gfmTableFromMarkdown(), gfmTaskListItemFromMarkdown()],
  });
}

export type Definitions = Map<string, string>;

/** 참조 링크의 주소 모음 */
export function definitionsOf(root: Root): Definitions {
  const out: Definitions = new Map();
  const visit = (n: Nodes): void => {
    if (n.type === 'definition' && !out.has(n.identifier)) out.set(n.identifier, n.url);
    if ('children' in n) n.children.forEach(visit);
  };
  visit(root);
  return out;
}
