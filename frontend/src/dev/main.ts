import '../styles';
import { mount } from 'svelte';
import { applyTheme } from '../lib/theme';
import Kit from './Kit.svelte';

const theme = new URLSearchParams(location.search).get('theme');
if (theme === 'light' || theme === 'dark') applyTheme(theme);
mount(Kit, { target: document.getElementById('app')! });
