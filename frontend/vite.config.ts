import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';

// 글꼴 묶음과 수식의 CSS 는 woff2 와 woff, ttf 를 함께 가리킨다. 지원하는 브라우저는 모두 woff2 를 읽는다
function woff2Only(): Plugin {
  return {
    name: 'woff2-only',
    enforce: 'pre',
    transform(code, id) {
      if (!/(@fontsource\/.*|katex\/dist\/katex\.min)\.css$/.test(id)) return null;
      return { code: code.replace(/,\s*url\([^)]*\.(woff|ttf)\)\s*format\(['"](woff|truetype)['"]\)/g, ''), map: null };
    },
  };
}

export default defineConfig({
  plugins: [woff2Only(), svelte()],
  server: {
    port: 4447,
    strictPort: true,
    proxy: {
      // 로컬 개발: backend(:4446)로 API 와 소켓 프록시. 연 주소(Host)를 그대로 넘긴다
      '/api': { target: 'http://localhost:4446', ws: true, changeOrigin: false },
    },
  },
  build: {
    target: 'es2022',
    // CSP 가 같은 출처의 파일만 허용하므로 작은 파일도 data: 로 넣지 않는다
    assetsInlineLimit: 0,
  },
});
