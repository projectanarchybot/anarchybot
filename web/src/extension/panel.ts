import '../app.css'
import { mount } from 'svelte'
import { speak } from '../lib/texts'

// Before anything that reads the words is loaded.
const words = { pt: () => import('../lib/words/pt'), en: () => import('../lib/words/en'), es: () => import('../lib/words/es') }[window.language]()
speak((await words).default)
const [{ default: PanelScreen }, { Panel }] = await Promise.all([import('./Panel.svelte'), import('./linked.svelte')])
const target = document.getElementById('app')
if (!target) throw new Error('the page has no #app')
document.documentElement.lang = { pt: 'pt-BR', en: 'en', es: 'es' }[window.language]
const panel = new Panel()
mount(PanelScreen, { target, props: { panel } })
await panel.start()
