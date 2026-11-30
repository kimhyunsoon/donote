export interface FolderNode {
  type: 'folder';
  name: string;
  path: string;
  children: TreeNode[];
}

export interface DocNode {
  type: 'doc';
  kind: 'md' | 'table' | 'cal';
  title: string;
  path: string;
}

export type TreeNode = FolderNode | DocNode;

export interface Tree {
  commit: string | null;
  nodes: TreeNode[];
}

export function labelOf(n: TreeNode): string {
  return n.type === 'folder' ? n.name : n.title;
}

export function iconOf(n: TreeNode): 'folder' | 'doc' | 'table' | 'calendar' {
  if (n.type === 'folder') return 'folder';
  if (n.kind === 'table') return 'table';
  return n.kind === 'cal' ? 'calendar' : 'doc';
}

export function find(nodes: TreeNode[], path: string): TreeNode | null {
  for (const n of nodes) {
    if (n.path === path) return n;
    if (n.type === 'folder' && path.startsWith(`${n.path}/`)) {
      const hit = find(n.children, path);
      if (hit) return hit;
    }
  }
  return null;
}

/** 제목으로 거른 문서 목록 (폴더를 펼쳐서) */
export function filterDocs(nodes: TreeNode[], q: string): DocNode[] {
  const needle = q.trim().toLowerCase();
  return nodes.flatMap((n) => {
    if (n.type === 'folder') return filterDocs(n.children, needle);
    return n.title.toLowerCase().includes(needle) ? [n] : [];
  });
}
