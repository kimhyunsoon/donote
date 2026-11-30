export type Kind = 'md' | 'table' | 'cal';

export interface FolderNode {
  type: 'folder';
  name: string;
  path: string;
  children: TreeNode[];
}

export interface DocNode {
  type: 'doc';
  kind: Kind;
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

export function iconOf(n: FolderNode | { type: 'doc'; kind: Kind }): 'folder' | 'doc' | 'table' | 'calendar' {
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
