/** The short sounds: one when a bot asks for a yes, another when one finishes. Made here, no file. */
import { untrack } from 'svelte'
import { choosable } from './agents'
import type { App } from './app.svelte'
import { isMuted } from './arranged'

export type Heard = 'asks' | 'done'

/** What there is to hear of, as it stands. */
export type Standing = { asks: { id: string; bot: string }[]; done: string[]; busy: string[] }

/** The sound a change is worth, of the bots that are not muted; a request before an answer. */
export function heard(before: Standing, now: Standing, muted: (botId: string) => boolean): Heard | undefined {
  const known = new Set(before.asks.map((one) => one.id))
  if (now.asks.some((one) => !known.has(one.id) && !muted(one.bot))) return 'asks'
  if (now.done.some((bot) => before.busy.includes(bot) && !muted(bot))) return 'done'
}

/** Each sound is two short notes, told apart by going up or down. */
const NOTES: Record<Heard, readonly number[]> = { asks: [660, 880], done: [784, 587] }
const NOTE_S = 0.09

let context: AudioContext | undefined

export function play(which: Heard): void {
  context ??= new AudioContext()
  const at = context.currentTime
  // One made before the person touched the page waits for that, and says nothing until then.
  void context.resume().catch(() => {})
  NOTES[which].forEach((pitch, index) => {
    const tone = context!.createOscillator()
    const volume = context!.createGain()
    const start = at + index * NOTE_S
    tone.frequency.value = pitch
    volume.gain.setValueAtTime(0, start)
    volume.gain.linearRampToValueAtTime(0.12, start + 0.01)
    volume.gain.exponentialRampToValueAtTime(0.001, start + NOTE_S)
    tone.connect(volume).connect(context!.destination)
    tone.start(start)
    tone.stop(start + NOTE_S)
  })
}

/** Several tabs open hear one sound between them. */
async function once(which: Heard): Promise<void> {
  if (!('locks' in navigator)) return play(which)
  await navigator.locks.request('anarchy.sound', { ifAvailable: true }, async (lock) => {
    if (!lock) return
    play(which)
    await new Promise((done) => setTimeout(done, 500))
  })
}

/** Listens until the function returned is called. */
export function listen(app: App): () => void {
  let before: Standing | undefined
  return $effect.root(() => {
    $effect(() => {
      const workspace = app.workspace
      if (!workspace) return
      const bots = choosable(workspace.agents).map((bot) => ({ id: bot.id, state: app.stateOf(bot.id) }))
      const now: Standing = {
        asks: workspace.requests.map((one) => ({ id: one.approval.id, bot: one.agentId })),
        done: bots.filter((bot) => bot.state === 'done').map((bot) => bot.id),
        busy: bots.filter((bot) => bot.state === 'working' || bot.state === 'thinking').map((bot) => bot.id),
      }
      const was = before
      before = now
      if (!was) return
      untrack(() => {
        const which = heard(was, now, (bot) => isMuted(app.order, bot, Date.now()))
        // The call is what is being listened to, and the server knows the hours of quiet.
        if (!which || app.call) return
        app.ask({ type: 'way' }).then(
          (quietUntil) => (quietUntil === null ? void once(which) : undefined),
          () => {},
        )
      })
    })
  })
}
