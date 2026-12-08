import { createApp } from 'vue';
import './app.css';
import App from './App.vue';
const params = new URLSearchParams(location.search);
if (params.get('mode') === 'dark') document.documentElement.classList.add('dark');
document.documentElement.lang = params.get('lang') ?? 'de';
createApp(App).mount('#app');
