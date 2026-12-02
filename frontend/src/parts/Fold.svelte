<script lang="ts">
  // 토글을 접고 펴는 삼각형. 키보드는 글 칸에서 다루므로 Tab 순서에 넣지 않는다
  let { open, onclick }: { open: boolean; onclick: () => void } = $props();
</script>

<button type="button" class="fold" class:open tabindex="-1" aria-expanded={open} aria-label={open ? '접기' : '펼치기'} onmousedown={(e) => e.preventDefault()} {onclick}></button>

<style>
  .fold { position: relative; display: grid; place-items: center; width: 22px; height: 22px; border-radius: var(--rc); transition: background var(--t-fast) var(--ease); }
  .fold::before { content: ''; position: absolute; inset: calc((22px - var(--tap)) / 2); }
  .fold::after { content: ''; border: 5px solid transparent; border-left: 7px solid currentColor; border-right: 0; transform: translateX(1.5px); transition: transform var(--t) var(--ease); }
  .open::after { transform: translateY(1.5px) rotate(90deg); }
  .fold:active::after { transition-duration: var(--t-fast); }
  @media (hover: hover) {
    .fold:hover { background: var(--sel); }
  }
</style>
