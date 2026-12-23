import type { App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import type { CallListener, CallNews, CallState } from '../lib/protocol'
import { conversationHref, callHref } from '../lib/route'
import soundWorklet from './sound.worklet.js?url&no-inline'

/** A call whose line does not come back in this long is over. */
const LONGEST_FALL_MS = 2 * 60_000
/** A muted microphone this loud, for this many pieces, is somebody speaking. */
const SPEAKING = 0.15
const SPEAKING_PIECES = 6

type Sentence = { number: number; text: string }
type FromMicrophone = { samples: ArrayBuffer; level: number }
type FromSpeaker = { playing?: number; level?: number; drained?: true }

/** Calls the bot of a conversation, or goes back to the call that is on: a tab has one at a time. */
export function startCall(app: App, conversationId: string, agentId: string): void {
  if (!app.call) {
    app.call = new CallSession(app, conversationId, agentId)
    void app.call.start()
  }
  location.hash = callHref(app.call.conversationId)
}

/** The call this tab is in. It goes on while the person looks at other pages. */
export class CallSession implements CallListener {
  readonly conversationId: string
  readonly agentId: string
  state = $state<CallState>('calling')
  /** Since the call began, in milliseconds. */
  time = $state(0)
  muted = $state(false)
  /** The person spoke while muted, which is told once for each time. */
  unheard = $state(false)
  /** What the person says, or said last. */
  said = $state('')
  /** What of the answer is for reading, as markdown. */
  shown = $state('')
  endingSoon = $state<number>()
  /** Why the call could not be made. */
  problem = $state<string>()
  /** How loud the microphone and the bot are now, from 0 to 1. Read in the rhythm of who draws them. */
  heardLevel = 0
  spokenLevel = 0
  #sentences = $state.raw<Sentence[]>([])
  #playing = $state(0)
  /** The sentence that sounds, and the one that comes after it. */
  current = $derived(this.#sentences.find((one) => one.number === this.#playing))
  next = $derived(this.#sentences.find((one) => one.number > this.#playing))
  #app: App
  #id: string | undefined
  #context: AudioContext | undefined
  #stream: MediaStream | undefined
  #speaker: AudioWorkletNode | undefined
  #clock: ReturnType<typeof setInterval> | undefined
  #fallen: ReturnType<typeof setTimeout> | undefined
  #loud = 0
  #over = false

  constructor(app: App, conversationId: string, agentId: string) {
    this.#app = app
    this.conversationId = conversationId
    this.agentId = agentId
  }

  /** Asks for the microphone, which only a touch may lead to, and calls. */
  async start(): Promise<void> {
    try {
      this.#stream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
      })
    } catch {
      this.problem = window.isSecureContext ? t.voice.denied : t.voice.insecure
      return
    }
    try {
      await this.#wire(this.#stream)
      this.#app.onCall(this)
      this.#id = await this.#app.ask({
        type: 'callStart',
        conversationId: this.conversationId,
        language: t.language.startsWith('pt') ? 'pt' : 'en',
      })
    } catch {
      this.#release()
      this.problem = t.call.failed
      return
    }
    // The person may have hung up while the server was being reached.
    if (this.#over) return void this.#order('callHangUp')
    const began = Date.now()
    this.#clock = setInterval(() => (this.time = Date.now() - began), 1000)
  }

  async #wire(stream: MediaStream): Promise<void> {
    const context = (this.#context = new AudioContext())
    await context.audioWorklet.addModule(soundWorklet)
    const microphone = new AudioWorkletNode(context, 'call-microphone', { numberOfOutputs: 0 })
    microphone.port.onmessage = ({ data }: MessageEvent<FromMicrophone>) => this.#took(data)
    context.createMediaStreamSource(stream).connect(microphone)
    this.#speaker = new AudioWorkletNode(context, 'call-speaker', { numberOfInputs: 0 })
    this.#speaker.port.onmessage = ({ data }: MessageEvent<FromSpeaker>) => this.#sounded(data)
    this.#speaker.connect(context.destination)
  }

  #took({ samples, level }: FromMicrophone): void {
    this.heardLevel = level
    if (!this.muted) return this.#app.callSound(samples)
    this.#loud = level > SPEAKING ? this.#loud + 1 : 0
    if (this.#loud === SPEAKING_PIECES) this.unheard = true
  }

  #sounded({ playing, level, drained }: FromSpeaker): void {
    if (level !== undefined) this.spokenLevel = level
    if (playing !== undefined) this.#playing = playing
    if (playing === undefined && !drained) return
    void this.#order('callPlayed', { sentence: this.#playing, done: drained === true })
  }

  news(news: CallNews): void {
    this.#id ??= news.callId
    if (news.callId !== this.#id) return
    switch (news.news) {
      case 'state':
        this.state = news.state
        break
      case 'heard':
        this.said = news.text
        break
      case 'sentence':
        this.#sentences = [...this.#sentences.filter((one) => one.number >= this.#playing), news]
        this.#speaker?.port.postMessage(news.number)
        break
      case 'shown':
        this.shown = news.markdown
        break
      case 'hush':
        this.#speaker?.port.postMessage('clear')
        this.#sentences = this.#sentences.filter((one) => one.number <= this.#playing)
        break
      case 'endingSoon':
        this.endingSoon = news.minutes
        break
      case 'ended':
        this.#end()
    }
  }

  sound(samples: ArrayBuffer): void {
    this.#speaker?.port.postMessage(samples, [samples])
  }

  mute(): void {
    this.muted = !this.muted
    this.unheard = false
    this.#loud = 0
  }

  cardShown(approvalId: string): void {
    void this.#order('callCardShown', { approvalId })
  }

  hangUp(): void {
    void this.#order('callHangUp')
    this.#end()
  }

  /** The connection fell. */
  fell(): void {
    this.state = 'onHold'
    this.#speaker?.port.postMessage('clear')
    this.#fallen ??= setTimeout(() => this.#end(), LONGEST_FALL_MS)
  }

  /** The connection came back. */
  async back(): Promise<void> {
    clearTimeout(this.#fallen)
    this.#fallen = undefined
    if (this.#id === undefined) return
    try {
      await this.#app.ask({ type: 'callBack', callId: this.#id })
    } catch {
      this.#end()
    }
  }

  /** The server may have ended the call meanwhile, which needs no telling. */
  async #order<T extends 'callHangUp' | 'callPlayed' | 'callCardShown'>(type: T, more?: object): Promise<void> {
    if (this.#id === undefined) return
    await this.#app.ask({ type, callId: this.#id, ...more } as never).catch(() => undefined)
  }

  #release(): void {
    for (const track of this.#stream?.getTracks() ?? []) track.stop()
    void this.#context?.close()
    this.#context = undefined
    this.#app.onCall(undefined)
    clearInterval(this.#clock)
    clearTimeout(this.#fallen)
  }

  #end(): void {
    if (this.#over) return
    this.#over = true
    this.#release()
    this.#app.call = undefined
    if (location.hash === callHref(this.conversationId)) location.replace(conversationHref(this.conversationId))
  }
}
