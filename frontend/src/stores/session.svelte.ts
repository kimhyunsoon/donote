export interface Me {
  id: number;
  /** 화면에 보이는 이름. 로그인 아이디와 다를 수 있다 */
  name: string;
  /** 프로필 이모지. 없으면 기본 모양 */
  emoji?: string | null;
}

class Session {
  state = $state<'checking' | 'in' | 'out' | 'unreachable'>('checking');
  id = $state(0);
  name = $state('');
  emoji = $state<string | null>(null);

  enter(me: Me): void {
    this.id = me.id;
    this.name = me.name;
    this.emoji = me.emoji ?? null;
    this.state = 'in';
  }

  expire(): void {
    this.id = 0;
    this.name = '';
    this.emoji = null;
    this.state = 'out';
  }
}

export const session = new Session();
