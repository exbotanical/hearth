import { createApp } from 'vue'

import './styles/tokens.css'
import './styles/base.css'

import App from './App.vue'
import { systemDarkPreference } from './lib/theme/appearance'

createApp(App, {
  fetcher: globalThis.fetch.bind(globalThis),
  page: document,
  preference: systemDarkPreference(query => globalThis.matchMedia(query)),
  storage: globalThis.localStorage,
  root: document.documentElement,
}).mount('#app')
