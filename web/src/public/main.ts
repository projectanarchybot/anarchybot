import '../app.css'
import { mount } from 'svelte'
import { speakPages } from '../lib/page-texts'
import { speak } from '../lib/texts'

const words = { pt: () => import('../lib/words/pt'), en: () => import('../lib/words/en'), es: () => import('../lib/words/es') }[window.language]()
speak((await words).default)
await speakPages()
// After the words, which some modules read as they load.
const { default: PublicPage } = await import('./PublicPage.svelte')
const target = document.getElementById('app')
if (!target) throw new Error('the page has no #app')
mount(PublicPage, { target })
