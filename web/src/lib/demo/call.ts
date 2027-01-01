import type { CallListener, CallNews, CallState, Conversation, Phone, Question } from '../protocol'
import { at } from './data'

const CALL_STATES = ['listening', 'thinking', 'speaking', 'onHold', 'asking'] as const satisfies CallState[]
/** How a call of the demo stands, as asked for in the address: ringing, on another device, or here. */
export const CALL_SCENES = [...CALL_STATES, 'ringing', 'elsewhere', 'site', 'recorded'] as const
export type CallScene = (typeof CALL_SCENES)[number]
/** As the drawing of the call on another device has it. */
const ON_ELSEWHERE_MS = 192_000
/** As the drawing of a recording has it. */
const RECORDING_MS = 134_000
/** Six minutes of what the server records, as `bytes` of a WAV. */
const SIX_MINUTES = 44 + 6 * 60 * 32_000

/** A conversation with one bot, with a call that was already made. */
export const callConversation: Conversation = {
  id: 'presente',
  title: 'Presente da mamãe',
  agentIds: ['dora'],
  hasOlder: false,
  messages: [
    { id: 'presente-1', at: at(14, 30), text: 'Quero um presente para minha mãe.' },
    { id: 'presente-2', agentId: 'dora', at: at(14, 31), text: 'Que tal um kit de ervas?' },
    { id: 'presente-3', at: at(14, 32), text: 'Pode ser.' },
  ],
  activities: [{ agentId: 'ivo', state: 'working', since: at(14, 30), step: { kind: 'web', target: 'os preços e a entrega' } }],
  calls: [
    {
      id: 'call-1',
      agentId: 'dora',
      startedAt: at(14, 30),
      endedAt: at(14, 33),
      summary: 'Você escolheu o kit de ervas, R$ 149. Chega na quinta.',
      arranged: ['Lembrete para comprar hoje às 18:00'],
    },
  ],
}

/** What is heard, shown and said in a call of the demo. */
export type CallScript = { heard: string; shown?: string; sentences: [string, string] }

const PRESENT: CallScript = {
  heard: 'Ela gosta de planta.',
  shown: '1. Kit de ervas, R$ 149\n2. Vaso de cerâmica, R$ 180\n3. Orquídea, R$ 95',
  sentences: ['Achei três opções até duzentos reais.', 'A primeira é um kit de ervas, por cento e quarenta e nove.'],
}

/** Plays a call that stands still in one state, with what a screen of it shows. */
export class DemoCall {
  #scene: CallScene
  #script: CallScript
  #listener: CallListener | undefined

  constructor(scene: CallScene, script: CallScript = PRESENT) {
    this.#scene = scene
    this.#script = script
  }

  /** The conversation the calls are in, with a recording where one was made. */
  conversation(): Conversation {
    if (this.#scene !== 'recorded') return callConversation
    const heard = 'Marina: Ela gosta de planta.\nDora: Achei três opções até duzentos reais.'
    const recorded = { agentId: 'dora', at: at(14, 20) }
    return { ...callConversation, attachments: [{ id: 'gravacao', name: 'Ligação com Dora.wav', bytes: SIX_MINUTES, kind: 'other', heard, recorded }] }
  }

  listen(listener?: CallListener): void {
    this.#listener = listener
  }

  /** What the person is told of calls of theirs before making one. */
  phone(): Phone {
    const call = { id: 'demo-call', agentId: 'dora', conversationId: callConversation.id }
    if (this.#scene === 'ringing') return { ringing: call }
    if (this.#scene === 'elsewhere') return { ongoing: { ...call, since: Date.now() - ON_ELSEWHERE_MS, phone: false } }
    return {}
  }

  ask(question: Extract<Question, { type: `call${string}` }>): string | undefined {
    const { type } = question
    if (type !== 'callStart' && type !== 'callAnswer' && type !== 'callTake') {
      if (type === 'callHangUp') this.#tell({ news: 'ended', why: 'hungUp' })
      else if (type === 'callRecord') this.#tell({ news: 'recording', ms: question.on ? RECORDING_MS : undefined })
      else if (type === 'callInvite') this.#bring(question.agentId)
      else if (type === 'callDismiss') this.#tell({ news: 'cast', speaker: 'dora', guests: [] })
      else if (type === 'callHold' && !question.held) this.#tell({ news: 'heard', text: this.#script.heard, done: true })
      return
    }
    setTimeout(() => this.#play())
    return 'demo-call'
  }

  /** One who was brought in speaks at once. */
  #bring(agentId: string): void {
    this.#tell({ news: 'cast', speaker: agentId, guests: [{ agentId, heardFrom: RECORDING_MS }] })
    this.#tell({ news: 'sentence', number: 3, text: 'Achei a ração por R$ 89.' })
    this.#listener?.sound(new ArrayBuffer(4800))
  }

  #play(): void {
    const state = CALL_STATES.find((one) => one === this.#scene) ?? 'listening'
    this.#tell({ news: 'state', state })
    if (this.#scene === 'site') this.#tell({ news: 'site' })
    this.#tell({ news: 'heard', text: this.#script.heard, done: true })
    if (this.#scene === 'asking') {
      this.#tell({ news: 'sentence', number: 1, text: 'Você ainda está aí?' })
      this.#listener?.sound(new ArrayBuffer(4800))
    }
    if (this.#scene !== 'speaking') return
    const { shown, sentences } = this.#script
    if (shown) this.#tell({ news: 'shown', markdown: shown })
    this.#tell({ news: 'sentence', number: 1, text: sentences[0] })
    // A moment of silence, so that the first sentence is the one that sounds.
    this.#listener?.sound(new ArrayBuffer(4800))
    this.#tell({ news: 'sentence', number: 2, text: sentences[1] })
  }

  #tell(news: DistributiveOmit<CallNews, 'type' | 'callId'>): void {
    this.#listener?.news({ type: 'call', callId: 'demo-call', ...news } as CallNews)
  }
}

type DistributiveOmit<T, K extends keyof T> = T extends unknown ? Omit<T, K> : never
