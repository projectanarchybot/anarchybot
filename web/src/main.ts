import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { App as State } from './lib/app.svelte'
import { DemoServer, readScene } from './lib/demo/server'
import { t } from './lib/texts'

const target = document.getElementById('app')
if (!target) throw new Error('the page has no #app')

document.documentElement.lang = t.language
mount(App, { target, props: { app: new State(new DemoServer(readScene(location.search))) } })
