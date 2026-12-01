export interface Question {
  title: string;
  detail?: string;
  /** 실행 버튼의 글 */
  action: string;
  danger?: boolean;
}

class Confirm {
  question = $state.raw<Question | null>(null);
  #done: ((yes: boolean) => void) | null = null;

  ask(question: Question): Promise<boolean> {
    this.answer(false);
    this.question = question;
    return new Promise((resolve) => (this.#done = resolve));
  }

  answer(yes: boolean): void {
    const done = this.#done;
    this.#done = null;
    this.question = null;
    done?.(yes);
  }
}

export const confirm = new Confirm();
