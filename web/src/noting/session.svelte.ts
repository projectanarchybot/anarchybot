/**
 * The notes of a meeting this tab takes: the microphone and, where the browser gives it, the sound of
 * a tab or of the screen, joined here and sent in pieces while the meeting goes on. It begins only by
 * a touch, and goes on while the person looks at other pages.
 */
import type { App } from '../lib/app.svelte'
import { t } from '../lib/page-texts'
import { Refusal } from '../lib/protocol'
import { why } from '../lib/refusal'
import { remembered } from '../lib/storage'
import soundWorklet from '../calls/sound.worklet.js?url&no-inline'
import { CLEARED, openMicrophone } from '../voice/mic'
import { onDevice, type Kept } from './keep'
import { Cutter, QUIET, watch } from './pieces'
import { Sender } from './sender'

/** What a tab remembers of the notes it takes, so that they are there when it is opened again. */
const KEY = 'noting'
const EVERY_MS = 200

type Remembered = { id: string; conversationId: string; by?: string; listened: number; number: number }

export type State = 'starting' | 'listening' | 'paused' | 'finishing' | 'failed'

type FromMicrophone = { samples: ArrayBuffer; level: number }

/** Today where the person is, `YYYY-MM-DD`. */
const today = (): string => {
  const now = new Date()
  return new Date(now.getTime() - now.getTimezoneOffset() * 60_000).toISOString().slice(0, 10)
}

/** Waits, or until the network comes back. */
const wait = (ms: number): Promise<void> =>
  new Promise((resolve) => {
    const done = () => {
      clearTimeout(timer)
      removeEventListener('online', done)
      resolve()
    }
    const timer = setTimeout(done, ms)
    addEventListener('online', done)
  })

export class NotingSession {
  readonly conversationId: string
  state = $state<State>('starting')
  /** How long it listened, without the pauses, in milliseconds. */
  time = $state(0)
  /** How loud it is now, from 0 to 1. */
  level = $state(0)
  /** It heard nothing for long, and asks whether the meeting goes on. */
  asking = $state(false)
  /** What is wrong, or why it stopped listening. */
  notice = $state<string>()
  /** The limit was reached: it can only be finished. */
  over = $derived(watch(this.time, 0) === 'limit')
  /** While it does, nothing else takes the microphone. */
  listening = $derived(this.state === 'listening')

  #app: App
  #id = ''
  #number = 0
  #cutter = new Cutter()
  #kept: Kept | undefined
  #sender: Sender | undefined
  #context: AudioContext | undefined
  #worklet: AudioWorkletNode | undefined
  #microphone: MediaStream | undefined
  #screen: MediaStream | undefined
  #clock: ReturnType<typeof setInterval> | undefined
  /** When the time was last counted, how long nothing was heard, and whether something was since. */
  #counted = 0
  #quiet = 0
  #loud = false
  /** The microphone was taken away, which may be before it begins to listen. */
  #lost = false
  /** Keeping is done in turn, so that the end waits for it. */
  #keeping: Promise<unknown> = Promise.resolve()

  private constructor(app: App, conversationId: string) {
    this.#app = app
    this.conversationId = conversationId
  }

  /** Called by the touch that asked for it, which the browser wants for the sound of the screen. */
  static async start(app: App, conversationId: string): Promise<void> {
    if (app.notetaking) return
    const session = (app.notetaking = new NotingSession(app, conversationId))
    if (!(await session.#capture())) return
    try {
      session.#id = await app.ask({ type: 'notingStart', conversationId, title: t.noting.title })
      const kept = await onDevice()
      await kept.clear()
      session.#use(kept)
    } catch (error) {
      session.#fail(why(error))
      return
    }
    // The person may have closed it while the server was asked.
    if (app.notetaking !== session) return session.#release()
    session.#remember()
    session.#listen()
  }

  /** The notes left when the page was closed, paused until the person says to go on. */
  static async restore(app: App): Promise<void> {
    const left = remembered.read(KEY)
    if (!left || app.notetaking) return
    const { id, conversationId, by, listened, number } = JSON.parse(left) as Remembered
    const kept = await onDevice()
    // Another person signed in on this device: what was recorded is not theirs.
    if (by !== app.workspace?.me?.id) {
      remembered.write(KEY)
      return void kept.clear()
    }
    const session = (app.notetaking = new NotingSession(app, conversationId))
    session.#id = id
    session.#number = number
    session.time = listened
    session.state = 'paused'
    session.#use(kept)
    if ((await session.#send()) === 'gone') session.close()
  }

  pause(notice?: string): void {
    if (this.state !== 'listening') return
    this.#count()
    this.state = 'paused'
    this.notice = notice
    this.asking = false
    this.level = 0
    clearInterval(this.#clock)
    this.#stop(this.#microphone)
    this.#microphone = undefined
    void this.#context?.suspend()
    this.#cut(this.#cutter.rest())
  }

  async resume(): Promise<void> {
    if (this.state !== 'paused' || this.over || this.#app.call) return
    this.state = 'starting'
    this.notice = undefined
    if (await this.#capture()) this.#listen()
  }

  /** The meeting goes on, though nothing is heard. */
  goOn(): void {
    this.#quiet = 0
    this.asking = false
  }

  /** Stops listening, sends what waits and asks for the record. */
  async finish(): Promise<void> {
    this.pause()
    this.#release()
    this.state = 'finishing'
    this.notice = undefined
    await this.#keeping
    const sent = await this.#send()
    if (sent === 'gone') return this.#fail(t.noting.gone)
    if (sent === 'closed') return this.#back(t.noting.again)
    try {
      const heard = await this.#app.ask({ type: 'notingFinish', id: this.#id, today: today() })
      if (!heard) return this.#fail(t.noting.unheard)
    } catch (error) {
      // Begun again elsewhere, or left for too long: the server has it no more.
      if (error instanceof Refusal && error.reason === 'missing') return this.#fail(t.noting.gone)
      return this.#back(why(error))
    }
    this.close()
  }

  /** Forgets it on this device, with the sound that waited. */
  close(): void {
    this.#release()
    this.#sender?.stop()
    void this.#kept?.clear()
    remembered.write(KEY)
    if (this.#app.notetaking === this) this.#app.notetaking = undefined
  }

  #back(notice: string): void {
    this.state = 'paused'
    this.notice = notice
  }

  #fail(notice: string): void {
    this.#release()
    this.state = 'failed'
    this.notice = notice
  }

  #use(kept: Kept): void {
    this.#kept = kept
    this.#sender = new Sender(this.#id, kept, ({ id, number, sound }) => this.#app.notePiece(id, number, sound), wait)
  }

  #send() {
    return this.#sender!.all()
  }

  /** The microphone, and the screen the first time. `false` when the microphone was refused. */
  async #capture(): Promise<boolean> {
    try {
      this.#screen ??= await this.#shareSound()
      const { stream, fellBack } = await openMicrophone(CLEARED)
      this.#microphone = stream
      if (fellBack) this.notice = t.voice.fellBack
      this.#lost = false
      for (const track of this.#microphone.getAudioTracks())
        track.onended = () => {
          this.#lost = true
          this.pause(t.noting.stopped)
        }
      await this.#wire()
      return true
    } catch {
      const notice = window.isSecureContext ? t.voice.denied : t.voice.insecure
      if (this.#id === '') this.#fail(notice)
      else {
        this.#stop(this.#microphone)
        this.#back(notice)
      }
      return false
    }
  }

  /** Nothing where the browser does not give it, or the person chose none: the microphone is enough. */
  async #shareSound(): Promise<MediaStream | undefined> {
    if (!navigator.mediaDevices.getDisplayMedia) return
    try {
      const screen = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true })
      if (screen.getAudioTracks().length > 0) return screen
      this.#stop(screen)
    } catch {
      // Choosing none is not worth telling.
    }
  }

  async #wire(): Promise<void> {
    let context = this.#context
    if (!context) {
      context = this.#context = new AudioContext()
      await context.audioWorklet.addModule(soundWorklet)
      // One channel, so that the two sounds are added into it.
      this.#worklet = new AudioWorkletNode(context, 'call-microphone', { numberOfOutputs: 0, channelCount: 1, channelCountMode: 'explicit' })
      this.#worklet.port.onmessage = ({ data }: MessageEvent<FromMicrophone>) => this.#took(data)
      if (this.#screen) context.createMediaStreamSource(this.#screen).connect(this.#worklet)
    }
    context.createMediaStreamSource(this.#microphone!).connect(this.#worklet!)
    await context.resume()
  }

  #listen(): void {
    this.state = 'listening'
    this.#quiet = 0
    this.#counted = Date.now()
    this.#clock = setInterval(() => this.#tick(), EVERY_MS)
    // A call may have begun while the microphone was asked for.
    if (this.#app.call) this.pause()
    else if (this.#lost) this.pause(t.noting.stopped)
  }

  #count(): void {
    const now = Date.now()
    this.time += now - this.#counted
    // What is heard now stands for the time the page could not count, as when it was out of sight.
    this.#quiet = this.#loud || this.level >= QUIET ? 0 : this.#quiet + (now - this.#counted)
    this.#loud = false
    this.#counted = now
  }

  /** Counts the time, and stops a meeting that was left on. */
  #tick(): void {
    this.#count()
    const what = watch(this.time, this.#quiet)
    this.asking = what === 'ask'
    if (what === 'limit') this.pause(t.noting.limit)
    else if (what === 'silent') this.pause(t.noting.silent)
  }

  #took({ samples, level }: FromMicrophone): void {
    if (this.state !== 'listening') return
    this.level = level
    this.#loud ||= level >= QUIET
    this.#cut(this.#cutter.take(new Int16Array(samples), level))
  }

  /** Puts a whole piece on the device, and sends it. */
  #cut(sound: Blob | undefined): void {
    if (!sound) return
    const piece = { id: this.#id, number: this.#number++, sound }
    this.#remember()
    this.#keeping = this.#keeping.then(() => this.#kept?.put(piece)).then(() => void this.#send())
  }

  #remember(): void {
    const left: Remembered = {
      id: this.#id,
      conversationId: this.conversationId,
      by: this.#app.workspace?.me?.id,
      listened: this.time,
      number: this.#number,
    }
    remembered.write(KEY, JSON.stringify(left))
  }

  #stop(stream: MediaStream | undefined): void {
    for (const track of stream?.getTracks() ?? []) {
      track.onended = null
      track.stop()
    }
  }

  #release(): void {
    clearInterval(this.#clock)
    this.#stop(this.#microphone)
    this.#stop(this.#screen)
    this.#microphone = this.#screen = undefined
    void this.#context?.close()
    this.#context = undefined
  }
}
