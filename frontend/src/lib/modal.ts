// 모달 히스토리 스택: 닫기는 모두 history.back() 을 지난다.
// 가장자리 스와이프와 뒤로 버튼이 닫기 버튼과 같은 경로가 되어 상태가 꼬이지 않는다.
interface Entry {
  /** 이 창의 히스토리 칸. 나중에 연 창일수록 크고, 다시 켜도 앞의 것보다 크다 */
  key: number;
  close: () => void;
}

const stack: Entry[] = [];
let last = 0;

// 틀이 바뀌어 등록만 푼 창의 칸이 남아 있을 수 있다. 그래서 깊이가 아니라 칸의 열린 차례로 견준다
window.addEventListener('popstate', () => {
  const key = typeof history.state?.modal === 'number' ? (history.state.modal as number) : 0;
  const top = stack.at(-1);
  // 이 칸보다 나중에 연 창을 닫는다
  if (top && top.key > key) {
    stack.pop()?.close();
    return;
  }
  // 닫힌 창의 칸에 왔다. 창을 다시 열지 않으므로 아무것도 바뀌지 않는 그 칸을 건너뛴다
  if (key > (top?.key ?? 0)) history.back();
});

export interface Modal {
  /** 맨 위에 있는지 */
  isTop: () => boolean;
  /** 닫기 요청. 히스토리를 한 칸 되돌린다 */
  requestClose: () => void;
  /** 틀이 바뀌어 화면째 사라질 때. 히스토리는 건드리지 않고 등록만 푼다 */
  release: () => void;
}

export function pushModal(onClose: () => void): Modal {
  last = Math.max(Date.now(), last + 1);
  const entry: Entry = { key: last, close: onClose };
  stack.push(entry);
  // 화면의 히스토리 칸 번호를 이어받아, 창 위에서 다른 화면으로 갔다가 돌아와도 같은 화면으로 안다
  history.pushState({ ...history.state, modal: entry.key }, '');
  return {
    isTop: () => stack.at(-1) === entry,
    requestClose: () => {
      if (stack.includes(entry)) history.back();
    },
    release: () => {
      const i = stack.indexOf(entry);
      if (i >= 0) stack.splice(i, 1);
    },
  };
}
