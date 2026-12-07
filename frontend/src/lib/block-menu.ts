import type { MenuItem } from './menu';

/** 블럭에서 '/' 로 여는 것 */
export const BLOCK_ITEMS: MenuItem[] = [
  { id: 'text', label: '텍스트', icon: 'text-t', words: ['text', 'plain', '글'] },
  { id: 'heading1', label: '큰 제목', icon: 'text-h-one', words: ['제목', 'heading 1', 'heading1', 'h1', 'title'] },
  { id: 'heading2', label: '중간 제목', icon: 'text-h-two', words: ['제목', 'heading 2', 'heading2', 'h2', 'title'] },
  { id: 'heading3', label: '작은 제목', icon: 'text-h-three', words: ['제목', 'heading 3', 'heading3', 'h3', 'title'] },
  { id: 'check', label: '체크박스', icon: 'check-square', end: 'ㅁ', words: ['checkbox', 'todo', 'to-do', 'task', '할 일'] },
  { id: 'bullet', label: '리스트', icon: 'list-bullets', end: '- 또는 1.', words: ['list', 'bullet', '목록'] },
  { id: 'toggle', label: '토글', icon: 'caret-right', end: '>', words: ['toggle', 'fold', 'collapse', '접기', '펼치기'] },
  { id: 'code', label: '코드', icon: 'code', end: '```', words: ['code', 'snippet', '```', '코드'] },
  { id: 'remind', label: '리마인더', icon: 'bell-ringing', words: ['reminder', 'alarm', '알림'] },
  { id: 'page', label: '페이지', icon: 'file', words: ['page'] },
  { id: 'pageref', label: '페이지 참조', icon: 'link', words: ['page reference', 'pageref', 'link', 'reference'] },
  { id: 'upload', label: '기기에서 파일 첨부', icon: 'paperclip', words: ['file', 'upload', 'attach', 'image', '파일', '첨부', '이미지', '사진'] },
  { id: 'fileref', label: '파일 참조', icon: 'image', words: ['file reference', 'fileref', 'reference', 'image'] },
];

/** 표의 내용 칸에서 고를 수 있는 것 */
export const CELL_ITEMS: MenuItem[] = BLOCK_ITEMS.filter((i) => ['remind', 'pageref', 'upload', 'fileref'].includes(i.id));

/** 요청 글에서 '/' 로 여는 것 */
export const REQUEST_ITEMS: MenuItem[] = BLOCK_ITEMS.filter((i) => ['upload', 'fileref', 'pageref'].includes(i.id)).sort(
  (a, b) => ['upload', 'fileref', 'pageref'].indexOf(a.id) - ['upload', 'fileref', 'pageref'].indexOf(b.id),
);

/** 블럭 메뉴의 '바꾸기' 에서 고르는 종류 */
export const TURN_ITEMS: MenuItem[] = BLOCK_ITEMS.filter((i) => ['text', 'heading1', 'heading2', 'heading3', 'check', 'bullet', 'toggle', 'code'].includes(i.id));

/** 블럭 손잡이의 메뉴 */
export const BLOCK_ACTIONS: MenuItem[] = [
  { id: 'up', label: '위로 옮기기', icon: 'arrow-up', key: 'Alt ↑' },
  { id: 'down', label: '아래로 옮기기', icon: 'arrow-down', key: 'Alt ↓' },
  { id: 'move', label: '다른 페이지로 옮기기', icon: 'arrow-square-out' },
  { id: 'remove', label: '지우기', icon: 'trash', danger: true },
];
