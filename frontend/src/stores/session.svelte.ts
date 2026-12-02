export interface Me {
  id: number;
  /** 화면에 보이는 이름. 로그인 아이디와 다를 수 있다 */
  name: string;
}

class Session {
  state = $state<'checking' | 'in' | 'out' | 'unreachable'>('checking');
  id = $state(0);
  name = $state('');

  enter(me: Me): void {
    this.id = me.id;
    this.name = me.name;
    this.state = 'in';
  }

  expire(): void {
    this.id = 0;
    this.name = '';
    this.state = 'out';
  }
}

export const session = new Session();
