/** tokens.css 로 옮긴 animation 보다 조금 길다 */
const SHOWN = 2800;

// 방금 바뀐 곳. 잠시 비추고 끈다
class Lit {
  blocks = $state.raw<ReadonlySet<string>>(new Set());
  rows = $state.raw<ReadonlySet<string>>(new Set());
  #timer: ReturnType<typeof setTimeout> | undefined;

  show(blocks: Iterable<string>, rows: Iterable<string> = []): void {
    clearTimeout(this.#timer);
    this.blocks = new Set(blocks);
    this.rows = new Set(rows);
    this.#timer = setTimeout(() => {
      this.blocks = new Set();
      this.rows = new Set();
    }, SHOWN);
  }
}

export const lit = new Lit();
