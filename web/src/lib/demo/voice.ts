import type { Question, VoiceStatus, Workspace } from '../protocol'

const parts = (there: boolean): VoiceStatus['parts'] => [
  { kind: 'hearing', bytes: 671_607_391, there },
  { kind: 'speaking', bytes: 235_000_000, there },
  { kind: 'live', bytes: 682_859_140, there },
  { kind: 'english', bytes: 225_421_716, there: false },
]

export const HEARD = 'Quero dar um presente para minha mãe até duzentos reais, ela gosta de planta.'
/** What a test says was said, by `heard=` in the address. */
export const heard = (): string => new URLSearchParams(location.search).get('heard') ?? HEARD

type VoiceStep = Extract<Question['type'], 'voice' | 'voiceInstall' | 'voiceCancel' | 'voiceRemove'>

/** `old`: on, from before there were calls. */
export type VoiceStart = 'off' | 'on' | 'old' | 'unable'

/** Plays the part of the voice of the server: a download that ends by itself, and a quiet tone. */
export class DemoVoice {
  #status: VoiceStatus
  #tell: (voice: Workspace['voice']) => void

  constructor(start: VoiceStart, tell: (voice: Workspace['voice']) => void) {
    const state = start === 'old' ? 'on' : start
    this.#status =
      state === 'unable'
        ? { parts: parts(false), state, why: 'memory' }
        : { parts: parts(start === 'on').map((part) => (start === 'old' && part.kind !== 'live' ? { ...part, there: true } : part)), state }
    this.#tell = tell
  }

  ask(type: VoiceStep): VoiceStatus {
    if (type === 'voiceInstall') {
      this.#status = { parts: this.#status.parts, state: 'installing', done: 310_000_000, total: 1_589_466_531 }
      setTimeout(() => this.#status.state === 'installing' && this.#become('on'), 2500)
    } else if (type === 'voiceCancel' || type === 'voiceRemove') this.#become('off')
    // Read anew each time, as what comes from the server is.
    return { ...this.#status }
  }

  #become(state: 'off' | 'on'): void {
    this.#status = { parts: parts(state === 'on'), state }
    this.#tell(state)
  }

  /** Six seconds of a soft tone, as the server sends what it speaks. */
  sound(): ReadableStream<Uint8Array> {
    let sent = 0
    return new ReadableStream({
      pull(controller) {
        const view = new DataView(new ArrayBuffer(9600))
        for (let at = 0; at < 4800; at++) view.setInt16(at * 2, Math.sin(at / 9) * 600, true)
        controller.enqueue(new Uint8Array(view.buffer))
        if (++sent === 30) controller.close()
      },
    })
  }
}
