import '../app.css'
import { mount } from 'svelte'
import { firstWords, speak } from '../lib/texts'

// Before anything that reads the words is loaded.
speak((await firstWords()).default)
const [{ default: PanelScreen }, { Panel }] = await Promise.all([import('./Panel.svelte'), import('./linked.svelte')])
const target = document.getElementById('app')
if (!target) throw new Error('the page has no #app')
document.documentElement.lang = { pt: 'pt-BR', en: 'en', es: 'es' }[window.language]
const panel = new Panel()
mount(PanelScreen, { target, props: { panel } })
await panel.start()
