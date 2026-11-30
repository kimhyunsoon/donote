import { load, save } from '../lib/storage';

// PC 틀의 칸 폭과 접힘. 기기에 저장한다
export const TREE = { min: 200, max: 420, initial: 264 };
export const CHAT = { min: 300, max: 560, initial: 360 };

interface Saved {
  treeOpen: boolean;
  treeWidth: number;
  chatOpen: boolean;
  chatWidth: number;
}

function clamp(v: unknown, r: { min: number; max: number; initial: number }): number {
  return typeof v === 'number' && Number.isFinite(v)
    ? Math.round(Math.min(r.max, Math.max(r.min, v)))
    : r.initial;
}

class Panes {
  treeOpen = $state(true);
  treeWidth = $state(TREE.initial);
  chatOpen = $state(true);
  chatWidth = $state(CHAT.initial);

  constructor() {
    const s = load<Partial<Saved> | null>('panes', null) ?? {};
    this.treeOpen = s.treeOpen !== false;
    this.chatOpen = s.chatOpen !== false;
    this.treeWidth = clamp(s.treeWidth, TREE);
    this.chatWidth = clamp(s.chatWidth, CHAT);
  }

  setTree(open: boolean): void {
    this.treeOpen = open;
    this.store();
  }

  setChat(open: boolean): void {
    this.chatOpen = open;
    this.store();
  }

  resizeTree(w: number): void {
    this.treeWidth = clamp(w, TREE);
  }

  resizeChat(w: number): void {
    this.chatWidth = clamp(w, CHAT);
  }

  store(): void {
    const s: Saved = {
      treeOpen: this.treeOpen,
      treeWidth: this.treeWidth,
      chatOpen: this.chatOpen,
      chatWidth: this.chatWidth,
    };
    save('panes', s);
  }
}

export const panes = new Panes();
