import type { MenuItem } from './menu';

/** 블럭에서 '/' 로 여는 것 */
export const BLOCK_ITEMS: MenuItem[] = [
  { id: 'text', label: '텍스트', icon: 'text-t' },
  { id: 'heading1', label: '큰 제목', icon: 'text-h-one', words: ['제목'] },
  { id: 'heading2', label: '중간 제목', icon: 'text-h-two', words: ['제목'] },
  { id: 'heading3', label: '작은 제목', icon: 'text-h-three', words: ['제목'] },
  { id: 'check', label: '체크박스', icon: 'check-square' },
  { id: 'bullet', label: '리스트', icon: 'list-bullets', end: '- 또는 1.' },
  { id: 'remind', label: '리마인더', icon: 'bell-ringing' },
  { id: 'page', label: '페이지', icon: 'file' },
  { id: 'pageref', label: '페이지 참조', icon: 'link' },
  { id: 'upload', label: '기기에서 파일 첨부', icon: 'paperclip' },
  { id: 'fileref', label: '파일 참조', icon: 'image' },
];

/** 글에서 고를 수 있는 것 */
export const WRITE_ITEMS: MenuItem[] = BLOCK_ITEMS.filter((i) => !['remind', 'upload', 'fileref'].includes(i.id));

/** 요청 글에서 '/' 로 여는 것 */
export const REQUEST_ITEMS: MenuItem[] = BLOCK_ITEMS.filter((i) => ['upload', 'fileref', 'pageref'].includes(i.id)).sort(
  (a, b) => ['upload', 'fileref', 'pageref'].indexOf(a.id) - ['upload', 'fileref', 'pageref'].indexOf(b.id),
);

/** 블럭 손잡이의 메뉴 */
export const BLOCK_ACTIONS: MenuItem[] = [
  { id: 'up', label: '위로 옮기기', icon: 'arrow-up', key: 'Alt ↑' },
  { id: 'down', label: '아래로 옮기기', icon: 'arrow-down', key: 'Alt ↓' },
  { id: 'move', label: '다른 페이지로 옮기기', icon: 'arrow-square-out' },
  { id: 'remove', label: '지우기', icon: 'trash', danger: true },
];
