/**
 * The made-up ties with other systems. They start empty, as a new server does, and only the scene
 * of them has something tied already.
 */
import type { NotesFolder, SiteDesk, SiteLine, Tell, TelegramGroup, TiesQuestion, Visiting } from '../protocol'
import { at, DAY } from './data'

const WINDOW = 'https://casa.anarchy.example/s/exemplo'
const NOTES = '/home/ana/Notas'
const EVERY_KIND = { routines: true, flows: true, requests: true }

export class DemoTies {
  #tied: boolean
  #desks = new Map<string, NonNullable<SiteDesk['desk']>>()
  #visitors: Visiting[] = [
    { id: 'sabado', startedAt: at(14, 10), saidAt: at(14, 10), wantsPerson: false, last: 'Vocês entregam no sábado?', answered: true },
    { id: 'pedido', startedAt: at(11, 2), saidAt: at(11, 5), wantsPerson: true, last: 'Meu pedido veio errado', answered: false },
  ]
  #lines: SiteLine[] = [
    { who: 'visitor', text: 'Meu pedido veio errado', at: at(11, 2) },
    { who: 'bot', text: 'Sinto muito. Quer que eu chame uma pessoa?', at: at(11, 3) },
  ]
  #groups: TelegramGroup[]
  #tell: Tell
  #notes: NotesFolder
  #offered: boolean

  constructor(tied: boolean) {
    this.#tied = tied
    this.#offered = tied
    this.#groups = tied
      ? [
          { chat: '-1', title: 'Família', allowed: true },
          { chat: '-2', title: 'Vizinhos', allowed: false },
        ]
      : []
    this.#tell = {
      telling: tied ? { host: 'avisos.loja.example', ...EVERY_KIND } : null,
      calls: tied
        ? [
            { id: 'relatorio', kind: 'routine', name: 'Resumo da manhã', result: 'done', at: at(8, 0), state: 'sent', tries: 1 },
            { id: 'estoque', kind: 'flow', name: 'Conferir o estoque', result: 'failed', at: at(8, 0) - DAY, state: 'failed', tries: 6 },
          ]
        : [],
      key: null,
    }
    this.#notes = this.#noFolder()
  }

  answer(question: TiesQuestion): unknown {
    switch (question.type) {
      case 'siteDesk':
        return this.#desk(question.agentId)
      case 'putSiteDesk': {
        const { agentId, live, site, document = null, dailyUsd } = question
        this.#desks.set(agentId, { live, site, document, dailyUsd })
        return this.#desk(agentId)
      }
      case 'siteVisitors':
        return (this.#desks.get(question.agentId)?.live ?? this.#tied) ? this.#visitors : []
      case 'siteVisit':
        return this.#lines
      case 'answerVisitor':
        this.#lines = [...this.#lines, { who: 'person', text: question.text, at: Date.now() }]
        this.#visitors = this.#visitors.map((one) => (one.id === question.visit ? { ...one, wantsPerson: false, answered: true } : one))
        return this.#lines
      case 'telegramGroups':
        return this.#groups
      case 'allowTelegramGroup':
        this.#groups = this.#groups.map((one) => (one.chat === question.chat ? { ...one, allowed: question.allowed } : one))
        return this.#groups
      case 'tell':
        return this.#tell
      case 'putTell': {
        const { link, routines, flows, requests, newKey } = question
        const host = link ? new URL(link).host : (this.#tell.telling?.host ?? '')
        this.#tell = { ...this.#tell, telling: { host, routines, flows, requests } }
        return { ...this.#tell, key: link || newKey ? '4f1d9a0c7b2e5a8d3c6f0b1e9d4a7c2f' : null }
      }
      case 'removeTell':
        return (this.#tell = { telling: null, calls: [], key: null })
      case 'sendTellAgain':
        this.#tell = { ...this.#tell, calls: this.#tell.calls.map((one) => (one.id === question.id ? { ...one, state: 'waiting' } : one)) }
        return this.#tell
      case 'localAi':
        return this.#offered ? [{ name: 'Ollama', address: 'http://127.0.0.1:11434/v1', models: ['little:3b'] }] : []
      case 'dismissLocalAi':
        this.#offered = false
        return []
      // Nothing listens at what was typed; the made-up ones that are kept wait to be entered again.
      case 'whyNotConnected':
        return question.address === undefined ? 'signIn' : 'closed'
      case 'notesFolder':
        return this.#notes
      case 'setNotesFolder':
        this.#notes = question.folder ? { folder: question.folder, readable: true, notes: 128, found: [] } : this.#noFolder()
        return this.#notes
    }
  }

  #noFolder(): NotesFolder {
    return { folder: null, readable: false, notes: 0, found: this.#tied ? [NOTES] : [] }
  }

  #desk(agentId: string): SiteDesk {
    const desk = this.#desks.get(agentId) ?? null
    return { desk, window: desk && WINDOW, able: true }
  }
}
