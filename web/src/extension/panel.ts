import '../app.css'
import { mount } from 'svelte'
import { speak } from '../lib/texts'

// Before anything that reads the words is loaded.
speak((await (window.language === 'pt' ? import('../lib/words/pt') : import('../lib/words/en'))).default)
const [{ default: PanelScreen }, { Panel }] = await Promise.all([import('./Panel.svelte'), import('./linked.svelte')])
const target = document.getElementById('app')
if (!target) throw new Error('the page has no #app')
document.documentElement.lang = window.language === 'pt' ? 'pt-BR' : 'en'
const panel = new Panel()
mount(PanelScreen, { target, props: { panel } })
await panel.start()
