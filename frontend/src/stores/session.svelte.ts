export interface Me {
  id: number;
  /** 화면에 보이는 이름. 로그인 아이디와 다를 수 있다 */
  name: string;
  /** 프로필 이모지. 없으면 기본 모양 */
  emoji?: string | null;
  /** 관리자(모든 계정이 함께 읽는 기억의 오너) */
  admin: boolean;
  /** 회사 이름. 모든 계정이 함께 읽는 기억에 붙는다 */
  company: string;
}

class Session {
  state = $state<'checking' | 'in' | 'out' | 'unreachable'>('checking');
  id = $state(0);
  name = $state('');
  emoji = $state<string | null>(null);
  admin = $state(false);
  company = $state('');

  enter(me: Me): void {
    this.id = me.id;
    this.name = me.name;
    this.emoji = me.emoji ?? null;
    this.admin = me.admin;
    this.company = me.company;
    this.state = 'in';
  }

  expire(): void {
    this.id = 0;
    this.name = '';
    this.emoji = null;
    this.admin = false;
    this.company = '';
    this.state = 'out';
  }
}

export const session = new Session();
