import type { CallListener, CallNews, CallState, Conversation, Question } from '../protocol'
import { at } from './data'

export const CALL_STATES = ['listening', 'thinking', 'speaking', 'onHold', 'asking'] as const satisfies CallState[]
/** How a call of the demo stands, as asked for in the address. */
export type CallScene = (typeof CALL_STATES)[number]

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
  activities: [{ agentId: 'ivo', state: 'working', since: at(14, 30), step: { kind: 'web', target: 'Ivo compara preços e entrega' } }],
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

const SENTENCES = ['Achei três opções até duzentos reais.', 'A primeira é um kit de ervas, por cento e quarenta e nove.']

/** Plays a call that stands still in one state, with what a screen of it shows. */
export class DemoCall {
  #scene: CallScene
  #listener: CallListener | undefined

  constructor(scene: CallScene) {
    this.#scene = scene
  }

  listen(listener?: CallListener): void {
    this.#listener = listener
  }

  ask(type: Extract<Question['type'], `call${string}`>): string | undefined {
    if (type !== 'callStart') {
      if (type === 'callHangUp') this.#tell({ news: 'ended', why: 'hungUp' })
      return
    }
    setTimeout(() => this.#play())
    return 'demo-call'
  }

  #play(): void {
    this.#tell({ news: 'state', state: this.#scene })
    this.#tell({ news: 'heard', text: 'Ela gosta de planta.', done: true })
    if (this.#scene === 'asking') {
      this.#tell({ news: 'sentence', number: 1, text: 'Você ainda está aí?' })
      this.#listener?.sound(new ArrayBuffer(4800))
    }
    if (this.#scene !== 'speaking') return
    this.#tell({ news: 'shown', markdown: '1. Kit de ervas, R$ 149\n2. Vaso de cerâmica, R$ 180\n3. Orquídea, R$ 95' })
    this.#tell({ news: 'sentence', number: 1, text: SENTENCES[0]! })
    // A moment of silence, so that the first sentence is the one that sounds.
    this.#listener?.sound(new ArrayBuffer(4800))
    this.#tell({ news: 'sentence', number: 2, text: SENTENCES[1]! })
  }

  #tell(news: DistributiveOmit<CallNews, 'type' | 'callId'>): void {
    this.#listener?.news({ type: 'call', callId: 'demo-call', ...news } as CallNews)
  }
}

type DistributiveOmit<T, K extends keyof T> = T extends unknown ? Omit<T, K> : never
