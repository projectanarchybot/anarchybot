/** What the extension of the browser asks of a page of the program, in the tab the person is on. */
import type { App } from './app.svelte'
import { EXTENSION_ANSWERS, EXTENSION_ASKS } from './protocol'

/** Answers with a code good once, as the card of the extension gives. Returns what stops it. */
export function answerExtension(app: App): () => void {
  async function heard(event: MessageEvent) {
    const said = event.data as { anarchy?: string } | null
    if (event.source !== window || event.origin !== location.origin || said?.anarchy !== EXTENSION_ASKS) return
    // Who is refused gets no answer, and the extension says it could not.
    const pairing = await app.ask({ type: 'linkExtension' }).catch(() => undefined)
    if (pairing) window.postMessage({ anarchy: EXTENSION_ANSWERS, code: pairing.code }, location.origin)
  }
  const listen = (event: MessageEvent) => void heard(event)
  window.addEventListener('message', listen)
  return () => window.removeEventListener('message', listen)
}
