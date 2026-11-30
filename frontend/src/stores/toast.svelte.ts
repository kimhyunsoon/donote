class Toast {
  message = $state('');
  #timer: ReturnType<typeof setTimeout> | undefined;

  show(message: string, duration = 4000): void {
    clearTimeout(this.#timer);
    this.message = message;
    this.#timer = setTimeout(() => (this.message = ''), duration);
  }
}

export const toast = new Toast();
