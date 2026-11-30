<script lang="ts" module>
  const PATHS = {
    search: 'M11 4a7 7 0 1 0 0 14a7 7 0 0 0 0-14M16.2 16.2L20.5 20.5',
    folder: 'M3.5 7a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z',
    doc: 'M6 3.5h8l4 4v13H6zM13.5 3.5V8H18M9 12h6M9 15.5h6',
    table: 'M4 5.5h16v13H4zM4 10h16M4 14.2h16M10 5.5v13',
    calendar: 'M4 6h16v14H4zM4 10.5h16M8.5 3.5V8M15.5 3.5V8',
    chat: 'M4 5h16v11.5h-8.5L7 20v-3.5H4z',
    settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.8v4.4M9 14.8v4.4',
    back: 'M15 4.5L7.5 12L15 19.5',
    chevron: 'M9.5 6l6 6l-6 6',
    more: 'M5.5 12h.01M12 12h.01M18.5 12h.01',
    close: 'M6 6l12 12M18 6L6 18',
    side: 'M4 5h16v14H4zM9.5 5v14',
    send: 'M12 19.5V5M6 11l6-6l6 6',
    file: 'M19 11.5l-7.3 7.3a4.5 4.5 0 0 1-6.4-6.4l7.6-7.6a3 3 0 0 1 4.3 4.3l-7.6 7.5a1.5 1.5 0 0 1-2.1-2.1l7-7',
    filter: 'M4 6.5h16M7 12h10M10 17.5h4',
    columns: 'M4 5h16v14H4zM9.3 5v14M14.7 5v14',
    up: 'M12 19V5.5M6.5 11L12 5.5l5.5 5.5',
    down: 'M12 5v13.5M6.5 13l5.5 5.5l5.5-5.5',
    plus: 'M12 5v14M5 12h14',
    camera: 'M4 8h3.5L9 5.5h6L16.5 8H20v11H4zM12 10a3.3 3.3 0 1 0 0 6.6a3.3 3.3 0 0 0 0-6.6',
    image: 'M4 5h16v14H4zM4 16l4.5-4.5l4 4l3-3L20 17M15.5 8.5h.01',
    list: 'M9 6.5h11M9 12h11M9 17.5h11M4.5 6.5h.01M4.5 12h.01M4.5 17.5h.01',
    check: 'M5 12.5l4.5 4.5L19 7.5',
    edit: 'M5 19l.8-4L16 4.8L19.2 8L9 18.2z',
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={name === 'more' ? 2.6 : 1.7}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={PATHS[name]} />
</svg>

<style>
  svg { display: block; flex-shrink: 0; }
</style>
