// 모달 히스토리 스택: 닫기는 모두 history.back() 을 지난다.
// 가장자리 스와이프와 뒤로 버튼이 닫기 버튼과 같은 경로가 되어 상태가 꼬이지 않는다.
interface Entry {
  close: () => void;
}

const stack: Entry[] = [];

window.addEventListener('popstate', () => {
  const depth = typeof history.state?.modal === 'number' ? (history.state.modal as number) : 0;
  if (stack.length > depth) {
    stack.pop()?.close();
    return;
  }
  // 앞으로 가기로 닫힌 창의 칸에 왔다. 창을 다시 열지 않으므로 아무것도 바뀌지 않는 그 칸을 건너뛴다
  if (depth > stack.length) history.back();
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
  const entry: Entry = { close: onClose };
  stack.push(entry);
  history.pushState({ modal: stack.length }, '');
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
