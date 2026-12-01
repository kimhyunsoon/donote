import './styles';
import { mount } from 'svelte';
import App from './App.svelte';

mount(App, { target: document.getElementById('app')! });

// 홈 화면 설치용. 개발 서버에서는 새로고침을 방해하지 않게 등록하지 않는다
if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js');
}

// 알림을 눌러 이 화면으로 돌아왔다
navigator.serviceWorker?.addEventListener('message', (e: MessageEvent<{ open?: unknown }>) => {
  const { open } = e.data;
  if (typeof open === 'string' && /^#\/(notice\/\d+)?$/.test(open)) location.hash = open;
});
