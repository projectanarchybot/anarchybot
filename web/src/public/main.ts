import '../app.css'
import { mount } from 'svelte'
import { speakPages } from '../lib/page-texts'
import { firstWords, speak } from '../lib/texts'

speak((await firstWords()).default)
await speakPages()
// After the words, which some modules read as they load.
const { default: PublicPage } = await import('./PublicPage.svelte')
const target = document.getElementById('app')
if (!target) throw new Error('the page has no #app')
mount(PublicPage, { target })
