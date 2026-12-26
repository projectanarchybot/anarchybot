import '../app.css'
import { mount } from 'svelte'
import Options from './Options.svelte'

const target = document.getElementById('app')
if (!target) throw new Error('the page has no #app')
document.documentElement.lang = { pt: 'pt-BR', en: 'en', es: 'es' }[window.language]
mount(Options, { target })
