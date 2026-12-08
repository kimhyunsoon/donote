// 열린 창의 스택. 창은 히스토리를 쓰지 않아 뒤로 가기와 앞으로 가기는 늘 화면을 옮긴다.
// 다른 화면으로 옮겨 가면 열린 창을 모두 닫고, 가장자리 스와이프는 맨 위 창만 닫는다
interface Entry {
  close: () => void;
}

const stack: Entry[] = [];

window.addEventListener('hashchange', () => {
  for (const entry of stack.splice(0).reverse()) entry.close();
});

/** 맨 위 창을 닫는다. 닫을 창이 있었으면 true */
export function closeTop(): boolean {
  const top = stack.pop();
  top?.close();
  return top !== undefined;
}

export interface Modal {
  /** 맨 위에 있는지 */
  isTop: () => boolean;
  /** 닫는다 */
  requestClose: () => void;
  /** 틀이 바뀌어 화면째 사라질 때. 닫지 않고 등록만 푼다 */
  release: () => void;
}

export function pushModal(onClose: () => void): Modal {
  const entry: Entry = { close: onClose };
  stack.push(entry);
  const remove = (): boolean => {
    const i = stack.indexOf(entry);
    if (i >= 0) stack.splice(i, 1);
    return i >= 0;
  };
  return {
    isTop: () => stack.at(-1) === entry,
    requestClose: () => {
      if (remove()) entry.close();
    },
    release: () => void remove(),
  };
}
