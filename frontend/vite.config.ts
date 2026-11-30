import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [svelte()],
  server: {
    port: 4447,
    strictPort: true,
    proxy: {
      // 로컬 개발: backend(:4446)로 API 프록시
      '/api': 'http://localhost:4446',
    },
  },
  build: {
    target: 'es2022',
  },
});
