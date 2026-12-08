import { createApp } from 'vue'
import App from './App.vue'
import './app.css'
import { i18n } from './i18n'

/** The colour mode follows the system: `.dark` on `<html>`, updated live. */
function followSystemColourMode(): void {
  const query = window.matchMedia('(prefers-color-scheme: dark)')
  const apply = () => document.documentElement.classList.toggle('dark', query.matches)
  apply()
  query.addEventListener('change', apply)
}

followSystemColourMode()

createApp(App).use(i18n).mount('#app')
