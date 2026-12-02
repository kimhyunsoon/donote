import { untrack } from 'svelte';

export interface Notice {
  message: string;
  action?: { label: string; run: () => void };
}

class Toast {
  current = $state.raw<Notice | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;
  #covers = $state(0);

  /** 아래 막대 위의 창이나 시트가 열려 토스트 자리를 덮는다 */
  get covered(): boolean {
    return this.#covers > 0;
  }

  /** 덮는 동안 부르고 돌려준 것을 닫을 때 부른다. effect 에서 불러도 그 effect 가 이 값을 따라가지 않는다 */
  cover(): () => void {
    untrack(() => (this.#covers += 1));
    let done = false;
    return () => {
      if (done) return;
      done = true;
      untrack(() => (this.#covers -= 1));
    };
  }

  show(message: string, duration = 4000, action?: Notice['action']): void {
    clearTimeout(this.#timer);
    this.current = { message, action };
    this.#timer = setTimeout(() => this.hide(), duration);
  }

  hide(): void {
    clearTimeout(this.#timer);
    this.current = null;
  }
}

export const toast = new Toast();
