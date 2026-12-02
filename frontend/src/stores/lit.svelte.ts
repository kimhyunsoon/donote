import { length } from '../lib/motion';

// 방금 바뀐 곳. 잠시 비추고 끈다
class Lit {
  blocks = $state.raw<ReadonlySet<string>>(new Set());
  rows = $state.raw<ReadonlySet<string>>(new Set());
  #timer: ReturnType<typeof setTimeout> | undefined;

  show(blocks: Iterable<string>, rows: Iterable<string> = []): void {
    clearTimeout(this.#timer);
    this.blocks = new Set(blocks);
    this.rows = new Set(rows);
    // 비추는 움직임이 끝난 뒤에 끈다
    this.#timer = setTimeout(() => {
      this.blocks = new Set();
      this.rows = new Set();
    }, length('--t-lit') + 200);
  }
}

export const lit = new Lit();
