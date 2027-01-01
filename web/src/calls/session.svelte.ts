import { touch, type App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import type { CallGuest, CallListener, CallNews, CallState, Phone } from '../lib/protocol'
import { conversationHref, callHref } from '../lib/route'
import { remembered } from '../lib/storage'
import { spokenLanguage } from '../voice/listen'
import { CLEARED, openMicrophone } from '../voice/mic'
import { Showing, type Shows } from './showing'
import soundWorklet from './sound.worklet.js?url&no-inline'

/** A call whose line does not come back in this long is over. */
const LONGEST_FALL_MS = 2 * 60_000
/** A muted microphone this loud, for this many pieces, is somebody speaking. */
const SPEAKING = 0.15
const SPEAKING_PIECES = 6
/** How often what the person shows is looked at. */
const LOOK_MS = 1000

type Sentence = { number: number; text: string }
type FromMicrophone = { samples: ArrayBuffer; level: number }
type FromSpeaker = { playing?: number; level?: number; drained?: true }

/** The call the tab takes, where it is not one it makes: the one that rings, or the one on another device. */
type From = { ring: string } | { call: string; since: number }

/** Calls the bot of a conversation, or goes back to the call that is on: a tab has one at a time. */
export function startCall(app: App, conversationId: string, agentId: string, from?: From): void {
  // Never two at the microphone at once.
  app.notetaking?.pause()
  if (!app.call) {
    app.call = new CallSession(app, conversationId, agentId, from)
    void app.call.start()
  }
  location.hash = callHref(app.call.conversationId)
}

/** Answers the call that rings. */
export function answerCall(app: App, { id, conversationId, agentId }: NonNullable<Phone['ringing']>): void {
  startCall(app, conversationId, agentId, { ring: id })
}

/** Brings to this device the call that is on another. */
export function takeCall(app: App, { id, conversationId, agentId, since }: NonNullable<Phone['ongoing']>): void {
  startCall(app, conversationId, agentId, { call: id, since })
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
  /** What the person is showing, while they hold it on. */
  showing = $state.raw<Showing>()
  /** The microphone the person chose is not there, and the one of the system listens. */
  fellBack = $state(false)
  /** The camera was refused. */
  unseen = $state(false)
  /** Why the call could not be made. */
  problem = $state<string>()
  /** Since when the call is being recorded. */
  recording = $state<number>()
  notRecorded = $state(false)
  /** Who was brought in, and who speaks among all of them. */
  guests = $state.raw<CallGuest[]>([])
  speaker = $state<string>()
  /** The bot used its browser in this call, and whether what it does there is on screen. */
  sited = $state(false)
  watching = $state(false)
  /** Only what is held to be said is heard, which each person chooses for each device. */
  hold = $state(false)
  holding = $state(false)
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
  #microphone: AudioWorkletNode | undefined
  #source: MediaStreamAudioSourceNode | undefined
  #clock: ReturnType<typeof setInterval> | undefined
  #fallen: ReturnType<typeof setTimeout> | undefined
  #loud = 0
  #looked = 0
  #over = false
  #from: From | undefined

  constructor(app: App, conversationId: string, agentId: string, from?: From) {
    this.#app = app
    this.conversationId = conversationId
    this.agentId = agentId
    this.#from = from
    this.hold = remembered.read(this.#holdKey()) !== undefined
  }

  #holdKey(): string {
    return `anarchy.hold.${this.#app.person}`
  }

  /** Asks for the microphone, which only a touch may lead to, and calls. */
  async start(): Promise<void> {
    try {
      await this.#open()
    } catch {
      this.problem = window.isSecureContext ? t.voice.denied : t.voice.insecure
      return
    }
    try {
      await this.#wire()
      this.#app.onCall(this)
      this.#id = await this.#reach()
    } catch {
      this.#release()
      this.problem = t.call.failed
      return
    }
    // The person may have hung up while the server was being reached.
    if (this.#over) return void this.#order('callHangUp')
    const began = this.#from && 'since' in this.#from ? this.#from.since : Date.now()
    this.time = Math.max(0, Date.now() - began)
    this.#clock = setInterval(() => (this.time = Date.now() - began), 1000)
  }

  /** Makes the call, or takes the one there is, and says which it is. */
  async #reach(): Promise<string> {
    const from = this.#from
    const how = { language: spokenLanguage(), phone: touch.current } as const
    if (!from) return this.#app.ask({ type: 'callStart', conversationId: this.conversationId, ...how })
    if ('ring' in from) return this.#app.ask({ type: 'callAnswer', ringId: from.ring, ...how })
    // What is told of the call may arrive before the answer to the asking.
    this.#id = from.call
    await this.#app.ask({ type: 'callTake', callId: from.call, ...how })
    return from.call
  }

  /** A microphone unplugged in the middle of the call gives way to that of the system. */
  async #open(): Promise<void> {
    const { stream, fellBack } = await openMicrophone(CLEARED)
    this.#stream = stream
    this.fellBack ||= fellBack
    for (const track of stream.getAudioTracks()) track.onended = () => void this.#replace()
  }

  async #replace(): Promise<void> {
    try {
      await this.#open()
    } catch {
      this.hangUp()
      return
    }
    // The call may have ended while the microphone was asked for.
    if (this.#over) return this.#letGo()
    this.fellBack = true
    if (this.#microphone) this.#listenTo()
  }

  #listenTo(): void {
    this.#source?.disconnect()
    this.#source = this.#context!.createMediaStreamSource(this.#stream!)
    this.#source.connect(this.#microphone!)
  }

  async #wire(): Promise<void> {
    const context = (this.#context = new AudioContext())
    await context.audioWorklet.addModule(soundWorklet)
    this.#microphone = new AudioWorkletNode(context, 'call-microphone', { numberOfOutputs: 0 })
    this.#microphone.port.onmessage = ({ data }: MessageEvent<FromMicrophone>) => this.#took(data)
    this.#listenTo()
    this.#speaker = new AudioWorkletNode(context, 'call-speaker', { numberOfInputs: 0 })
    this.#speaker.port.onmessage = ({ data }: MessageEvent<FromSpeaker>) => this.#sounded(data)
    this.#speaker.connect(context.destination)
  }

  #took({ samples, level }: FromMicrophone): void {
    this.heardLevel = level
    // By the pace of the microphone, which a tab out of sight keeps and a timer does not.
    if (this.showing && Date.now() - this.#looked >= LOOK_MS) {
      this.#looked = Date.now()
      void this.showing.look()
    }
    if (this.hold) {
      if (this.holding) this.#app.callSound(samples)
      return
    }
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
      case 'recording':
        this.recording = news.ms === undefined ? undefined : Date.now() - news.ms
        this.notRecorded = false
        break
      case 'notRecorded':
        this.notRecorded = true
        break
      case 'site':
        // Shown by itself the first time, and then as the person left it.
        this.watching ||= !this.sited
        this.sited = true
        break
      case 'cast':
        this.guests = news.guests
        this.speaker = news.speaker
        break
      // The call went to another device, and goes on there.
      case 'moved':
      case 'ended':
        this.#end()
    }
  }

  /** Starts showing the screen or the camera, or ends the showing. */
  async show(kind: Shows): Promise<void> {
    if (this.showing) return this.#hide()
    this.unseen = false
    try {
      const showing = await Showing.of(kind, (jpeg) => this.#app.callPicture(jpeg), () => this.#hide())
      if (this.#over) return showing.stop()
      this.showing = showing
      this.#looked = 0
    } catch {
      // Choosing no screen is not worth telling; a camera that is refused is.
      this.unseen = kind === 'camera'
    }
  }

  #hide(): void {
    if (!this.showing) return
    this.showing.stop()
    this.showing = undefined
    this.#app.callPicture(new Uint8Array())
  }

  sound(samples: ArrayBuffer): void {
    this.#speaker?.port.postMessage(samples, [samples])
  }

  mute(): void {
    this.muted = !this.muted
    this.unheard = false
    this.#loud = 0
  }

  record(on: boolean): void {
    this.notRecorded = false
    void this.#order('callRecord', { on })
  }

  /** Brings a bot into the call. Fails when it cannot come, which the screen says. */
  async invite(agentId: string): Promise<void> {
    if (this.#id === undefined) return
    await this.#app.ask({ type: 'callInvite', callId: this.#id, agentId })
  }

  dismiss(agentId: string): void {
    void this.#order('callDismiss', { agentId })
  }

  holdToTalk(hold: boolean): void {
    this.release()
    this.hold = hold
    remembered.write(this.#holdKey(), hold ? '1' : undefined)
    this.unheard = false
  }

  press(): void {
    if (!this.hold || this.holding || this.#id === undefined) return
    this.holding = true
    void this.#order('callHold', { held: true })
  }

  release(): void {
    if (!this.holding) return
    this.holding = false
    void this.#order('callHold', { held: false })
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
    // The server lets go of what was held when the line falls.
    this.holding = false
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
      this.showing?.forget()
    } catch {
      this.#end()
    }
  }

  /** The server may have ended the call meanwhile, which needs no telling. */
  async #order<T extends 'callHangUp' | 'callPlayed' | 'callCardShown' | 'callRecord' | 'callHold' | 'callDismiss'>(type: T, more?: object): Promise<void> {
    if (this.#id === undefined) return
    await this.#app.ask({ type, callId: this.#id, ...more } as never).catch(() => undefined)
  }

  /** Lets go of the microphone. */
  #letGo(): void {
    for (const track of this.#stream?.getTracks() ?? []) track.stop()
  }

  #release(): void {
    this.showing?.stop()
    this.#letGo()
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
