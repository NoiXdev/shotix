import { createApp, h } from 'vue'
import './app.css'

/** The colour mode follows the system: `.dark` on `<html>`, updated live. */
function followSystemColourMode(): void {
  const query = window.matchMedia('(prefers-color-scheme: dark)')
  const apply = () => document.documentElement.classList.toggle('dark', query.matches)
  apply()
  query.addEventListener('change', apply)
}

followSystemColourMode()

// The main window (App.vue) comes with the components; until then an empty shell.
createApp({ render: () => h('main') }).mount('#app')
