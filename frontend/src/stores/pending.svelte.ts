import type { Edit } from '../lib/edits';

// 보냈거나 보낼 수정. 화면은 받은 내용 위에 이것을 얹어 보이므로, 빼면 저절로 되돌아간다
class Pending {
  list = $state.raw<Edit[]>([]);

  add(edit: Edit): void {
    this.list = [...this.list, edit];
  }

  /** 담긴 수정의 줄 번호가 바뀌었을 때 다시 얹는다 */
  touch(): void {
    this.list = [...this.list];
  }

  drop(edits: Edit[]): void {
    this.list = this.list.filter((e) => !edits.includes(e));
  }
}

export const pending = new Pending();
