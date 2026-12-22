import { mount } from 'svelte'
import App from './App.svelte'
import { App as State } from './lib/app.svelte'
import type { Connection } from './lib/protocol'
import { LiveServer, liveAddress } from './lib/server'
import { t } from './lib/texts'

/** The made-up project is only downloaded when the address asks for one of its scenes. */
async function connect(): Promise<Connection> {
  const scene = new URLSearchParams(location.search).get('scene')
  if (scene === null) return new LiveServer(liveAddress(location))
  const { DemoServer, readScene } = await import('./lib/demo/server')
  return new DemoServer(readScene(scene))
}

export async function start(): Promise<void> {
  const target = document.getElementById('app')
  if (!target) throw new Error('the page has no #app')
  document.documentElement.lang = t.language
  mount(App, { target, props: { app: new State(await connect()) } })
}
