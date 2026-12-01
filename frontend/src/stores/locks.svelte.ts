// 요청을 처리하는 동안 고치지 않는 블럭
class Locks {
  ids = $state.raw<ReadonlySet<string>>(new Set());

  set(ids: Iterable<string>): void {
    this.ids = new Set(ids);
  }
}

export const locks = new Locks();
