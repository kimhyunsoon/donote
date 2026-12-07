const UI_ICONS = [
  'magnifying-glass', 'arrows-clockwise', 'text-t', 'text-h', 'text-h-one', 'text-h-two', 'text-h-three', 'check-square', 'list-bullets', 'list-numbers',
  'bell', 'bell-ringing', 'file', 'link', 'paperclip', 'image', 'user', 'at', 'gear', 'trash', 'table', 'calendar-blank', 'wifi-slash', 'file-pdf',
  'arrow-up', 'arrow-down', 'arrow-square-out', 'arrow-u-up-left', 'currency-krw', 'text-align-left', 'tag', 'sliders-horizontal', 'funnel',
  'sort-ascending', 'sort-descending', 'download-simple', 'eye', 'columns-plus-right', 'sign-out', 'plugs', 'rows', 'swatches',
  'x', 'plus', 'caret-left', 'caret-right', 'caret-down', 'check', 'dots-three',
  'sidebar-simple', 'note-pencil', 'sparkle', 'arrows-out-line-horizontal', 'arrows-in-line-horizontal', 'arrow-bend-up-right', 'pencil-simple', 'smiley', 'user-circle',
  'chats', 'arrow-clockwise', 'arrow-counter-clockwise', 'palette', 'keyboard', 'code', 'copy',
] as const;

// 화면의 아이콘. 페이지와 글 속 아이콘은 이모지다(./emoji.ts)
export type IconName = (typeof UI_ICONS)[number];

const files = import.meta.glob<string>('./svg/*.svg', { eager: true, query: '?raw', import: 'default' });

export function svgOf(name: IconName): string {
  return files[`./svg/${name}.svg`] ?? '';
}
