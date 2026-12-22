import { mount } from 'svelte'
import App from './App.svelte'
import { App as State } from './lib/app.svelte'
// For what it listens to from the start.
import './lib/install.svelte'
import type { Connection } from './lib/protocol'
import { registerWorker } from './lib/push'
import { LiveServer, liveAddress } from './lib/server'
import { t } from './lib/texts'

/** The made-up project is only downloaded when the address asks for one of its scenes. */
async function connect(): Promise<Connection> {
  const scene = new URLSearchParams(location.search).get('scene')
  if (scene === null) {
    keepProgram()
    return new LiveServer(liveAddress(location))
  }
  const { DemoServer, readScene } = await import('./lib/demo/server')
  return new DemoServer(readScene(scene))
}

/** The service worker keeps the files of the program, and tells what was clicked in a notice. */
function keepProgram(): void {
  // Absent where the page is not in a safe context.
  if (!('serviceWorker' in navigator)) return
  navigator.serviceWorker.addEventListener('message', ({ data }: MessageEvent<{ type?: string; hash?: string }>) => {
    if (data.type === 'open' && data.hash) location.hash = data.hash
  })
  navigator.serviceWorker.startMessages()
  // After the page is up, so that nothing of the first screen waits for it.
  addEventListener('load', () => void registerWorker().catch((error: unknown) => console.warn(error)))
}

export async function start(): Promise<void> {
  const target = document.getElementById('app')
  if (!target) throw new Error('the page has no #app')
  document.documentElement.lang = t.language
  mount(App, { target, props: { app: new State(await connect()) } })
}
