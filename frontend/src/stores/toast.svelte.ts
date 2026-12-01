export interface Notice {
  message: string;
  action?: { label: string; run: () => void };
}

class Toast {
  current = $state.raw<Notice | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;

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
