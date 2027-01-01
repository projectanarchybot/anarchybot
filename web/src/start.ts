import { mount } from 'svelte'
import App from './App.svelte'
import { App as State } from './lib/app.svelte'
// For what it listens to from the start.
import './lib/install.svelte'
import type { Connection } from './lib/protocol'
import { LiveServer, liveAddress } from './lib/server'
import { t } from './lib/texts'
import { keptWay, opening } from './lib/way'
import { registerWorker } from './lib/worker'

/** The made-up project is only downloaded when the address asks for one of its scenes. */
async function connect(): Promise<Connection> {
  const address = new URLSearchParams(location.search)
  const scene = address.get('scene')
  if (scene === null) {
    keepProgram()
    return new LiveServer(liveAddress(location))
  }
  const { DemoServer, readScene } = await import('./lib/demo/server')
  const { CALL_SCENES } = await import('./lib/demo/call')
  const voice = address.get('voice')
  const call = CALL_SCENES.find((scene) => scene === address.get('call'))
  const asked = address.get('places')
  const { PLACES_STARTS } = await import('./lib/demo/places')
  const { COPIES_STARTS } = await import('./lib/demo/care')
  const copies = address.get('copies')
  return new DemoServer(
    readScene(scene),
    voice === 'off' || voice === 'on' || voice === 'old' || voice === 'unable' ? voice : undefined,
    call,
    PLACES_STARTS.find((start) => start === asked),
    COPIES_STARTS.find((start) => start === copies),
    address.get('mail') === 'new',
  )
}

/** The service worker keeps the files of the program, and tells what was clicked in a notice. */
function keepProgram(): void {
  // Absent where the page is not in a safe context.
  if (!('serviceWorker' in navigator)) return
  navigator.serviceWorker.addEventListener('message', ({ data }: MessageEvent<{ type?: string; hash?: string }>) => {
    if (data.type === 'open' && data.hash) location.hash = data.hash
  })
  navigator.serviceWorker.startMessages()
  // Not on `load`, which may be over by now. Nothing waits for it, and it downloads nothing but itself.
  void registerWorker().catch((error: unknown) => console.warn(error))
}

export async function start(): Promise<void> {
  const target = document.getElementById('app')
  if (!target) throw new Error('the page has no #app')
  document.documentElement.lang = t.language
  // Before anything reads the address: entering with none leads where the person chose.
  const first = location.hash === '' ? opening(keptWay()) : undefined
  if (first) location.replace(first)
  mount(App, { target, props: { app: new State(await connect()) } })
}
