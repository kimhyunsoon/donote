class Session {
  state = $state<'checking' | 'in' | 'out' | 'unreachable'>('checking');
  username = $state('');

  enter(username: string): void {
    this.username = username;
    this.state = 'in';
  }

  expire(): void {
    this.username = '';
    this.state = 'out';
  }
}

export const session = new Session();
