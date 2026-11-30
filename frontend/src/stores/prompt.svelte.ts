// 쓰던 글과 대상은 틀 바깥에 둔다. 두 틀의 입력칸이 같은 값을 쓴다
class Prompt {
  draft = $state('');
  /** 문서별 프롬프트의 대상. null 이면 전역 */
  scopePath = $state<string | null>(null);
  /** 모바일에서는 시트, 좁은 PC 에서는 겹친 대화 칸이 열려 있는지 */
  open = $state(false);

  openFor(path: string | null): void {
    this.scopePath = path;
    this.open = true;
  }

  clear(): void {
    this.draft = '';
    this.scopePath = null;
    this.open = false;
  }
}

export const prompt = new Prompt();
