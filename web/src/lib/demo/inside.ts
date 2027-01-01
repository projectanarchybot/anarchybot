/** What is inside a conversation and what a bot keeps there, and the scene of their drawings. */
import {
  Refusal,
  type Agent,
  type BotRules,
  type BotTable,
  type Conversation,
  type InsideQuestion,
  type Made,
  type Message,
  type ModelChange,
  type ModelOffer,
  type Pin,
  type ServerEvent,
  type TableRow,
  type Workspace,
} from '../protocol'
import { at, DAY, yesterday } from './data'
import { routine } from './routines'
import { replaced, without } from './settings'
import { DemoSubject } from './subject'
import { readNumber } from '../../things/money'

const nina: Agent = { id: 'nina', name: 'Nina', role: 'Agenda e lembretes', shape: 'arch', color: 'orange', engine: 'claude', model: 'Sonnet', effort: 'medium', spentUsd: 4.1 }
const tobias: Agent = { id: 'tobias', name: 'Tobias', role: 'Contas e gastos', shape: 'clover', color: 'blue', engine: 'claude', model: 'Sonnet 5.6' }

const said = (id: string, when: number, text: string, agentId?: string, more: Partial<Message> = {}): Message => ({ id, at: when, text, agentId, ...more })

const quiet = { hasOlder: false, activities: [] }
const ofNina = (id: string, title: string, messages: Message[]): Conversation => ({ ...quiet, id, title, agentIds: ['nina'], messages })

const BILLS = 'contas-dezembro'

export const insideConversations: Conversation[] = [
  {
    ...ofNina('dentista', 'Dentista da Bia', [
      said('y1', yesterday(17), 'A Bia só pode depois das 14:00.'),
      said('y2', yesterday(18), 'Levar a carteirinha e o exame de março.', 'nina'),
      said('d1', at(9, 8), 'Marca o dentista da Bia para esta semana?'),
      said('d2', at(9, 10), 'Achei dois horários: quinta às 15:00 e sexta às 8:30. Qual fica melhor?', 'nina'),
      said('d3', at(9, 11), 'Quinta'),
      said('d4', at(9, 12), 'Pronto. Quinta, 15:00, com a doutora Paula. Pus na agenda e aviso uma hora antes.', 'nina'),
    ]),
    pins: ['d4', 'y2', 'y1'],
  },
  ofNina('nina-main', 'Bom dia', [said('n1', at(8, 0), 'Bom dia. Hoje tem três compromissos.', 'nina')]),
  ofNina('festa', 'Festa da escola', [said('f1', at(8, 47), 'Falta escolher a fantasia', 'nina')]),
  ofNina('carro', 'Revisão do carro', [said('c1', yesterday(16), 'Orçamento pedido', 'nina')]),
  ofNina('ferias', 'Férias de julho', [said('j1', at(10, 0) - 3 * DAY, 'Datas livres anotadas', 'nina')]),
  {
    ...quiet,
    id: 'contas',
    title: 'Contas do mês',
    agentIds: ['tobias'],
    messages: [
      said('t1', at(14, 0), 'Fecha as contas de dezembro', undefined, { routine: 'Contas da semana' }),
      said('t2', at(14, 2), 'Fechado: R$ 4.180, menos que novembro. Falta pagar só a internet.', 'tobias', {
        tookMs: 125_000,
        steps: [
          { id: 'ler', kind: 'read', target: 'extrato de dezembro', status: 'done' },
          { id: 'somar', kind: 'command', target: 'somar por tipo', status: 'done' },
          { id: 'avisar', kind: 'ask', target: 'Nina', status: 'done' },
        ],
      }),
    ],
    attachments: [{ id: BILLS, name: `${BILLS}.xlsx`, bytes: 24_000, kind: 'other', made: { message: 't2', detail: 'Planilha', sources: [] } }],
  },
]

const LEVELS = ['low', 'medium', 'high', 'xhigh', 'max']
const offered = (id: string, name: string, efforts: string[]): ModelOffer => ({ id, name, efforts, ...(efforts.length > 0 && { defaultEffort: 'medium' }) })

export const insideWorkspace: Workspace = {
  project: { id: 'casa', name: 'assistant', path: '~/assistant' },
  projects: [],
  models: {
    claude: ['Opus', 'Fable', 'Sonnet', 'Haiku'],
    codex: ['GPT-5.6 Sol', 'GPT-5.6 Luna'],
    offers: {
      claude: [
        offered('Opus', 'Opus 5.6', [...LEVELS, 'ultracode']),
        offered('Fable', 'Fable 5.2', [...LEVELS, 'ultracode']),
        offered('Sonnet', 'Sonnet 5.6', [...LEVELS, 'ultracode']),
        offered('Haiku', 'Haiku 5.5', []),
        { ...offered('claude-opus-4-6', 'Opus 4.6', LEVELS.slice(0, 3)), older: true },
        { ...offered('claude-sonnet-5', 'Sonnet 5', LEVELS.slice(0, 3)), older: true },
      ],
      codex: [offered('GPT-5.6 Sol', 'GPT-5.6 Sol', [...LEVELS, 'ultra', 'persistent']), offered('GPT-5.6 Luna', 'GPT-5.6 Luna', LEVELS)],
    },
  },
  agents: [nina, tobias],
  modes: [{ personId: 'owner', advanced: false, assistantId: 'nina', callsMe: 'Marina' }],
  conversations: insideConversations.map(({ id, title, agentIds, messages }) => {
    const { text, at: updatedAt } = messages.at(-1)!
    return { id, title, agentIds, latest: text, updatedAt, ...(id === 'nina-main' && { first: true as const }) }
  }),
  requests: [],
  live: [],
}

/** The order of the list, with what was not read yet. */
export const insideOrder = { bots: [], groups: [], apps: [], unread: ['festa'] }

export const insideRoutines = (['Lembrete do dentista', 'Aniversários', 'Semana que vem'] as const).map((name, index) =>
  routine(`nina-${index}`, name, 'nina', { kind: 'clock', days: [1], at: '08:00' }, { projectId: 'casa' }),
)

export const insideInstructions = 'Cuida dos horários da casa.'

/** The pinned one of the drawing says more than the message it points at. */
const PINNED_TEXT: Record<string, string> = { d4: 'Quinta, 15:00, com a doutora Paula. Rua das Flores, 120, segundo andar.' }

const files: Made[] = Array.from({ length: 8 }, (_, index) => ({ id: `arquivo-${index}`, kind: 'text', title: `Recibo ${index + 1}`, at: yesterday(10) }))
const pages: Made[] = ['Semana da Bia', 'Lista da festa'].map((title, index) => ({ id: `pagina-${index}`, kind: 'page', title, at: yesterday(11) }))

type Kept = { table: BotTable; rows: TableRow[] }

const drawnTables = (): Kept[] => [
  kept('remedios', 'Remédios da Bia', [{ name: 'Remédio', kind: 'text' }, { name: 'Até', kind: 'date' }], [['Vitamina D', '2026-12-31']]),
  kept('gastos', 'Gastos da casa', [{ name: 'Conta', kind: 'text' }, { name: 'Valor', kind: 'money', currency: 'BRL' }, { name: 'Paga', kind: 'yesno' }], [
    ['Luz', 18_990, true],
    ['Internet', 11_900, false],
  ]),
]

function kept(id: string, name: string, columns: BotTable['columns'], cells: TableRow['cells'][]): Kept {
  const rows = cells.map((one, index) => ({ id: index + 1, cells: one }))
  return { table: { id, agentId: 'nina', name, columns, changedAt: yesterday(9), rows: rows.length }, rows }
}

/** As long as a bot takes to answer a question apart. */
const ASIDE_MS = 600

export type Inside = { answer?: unknown; events?: ServerEvent[]; changed?: true }

export class DemoInside {
  #conversations: Map<string, Conversation>
  #subject: DemoSubject
  #drawn: boolean
  #tables: Kept[]
  #rules = new Map<string, BotRules>()
  /** The bots told of in full whatever the channels say. */
  #inFull = new Set<string>()
  /** The questions apart that were answered, until one is put in its conversation. */
  #asides = new Map<string, { conversationId: string; question: string; agentId: string; text: string }>()

  constructor(conversations: Map<string, Conversation>, drawn: boolean) {
    this.#conversations = conversations
    this.#subject = new DemoSubject(conversations)
    this.#drawn = drawn
    this.#tables = drawn ? drawnTables() : []
    if (drawn) this.#rules.set('nina', { folders: ['~/Documentos'], about: 'waiting' })
  }

  /** What the details of a bot count, in the scene of their drawing. */
  made(agentId: string): Made[] | undefined {
    return this.#drawn && agentId === 'nina' ? [...files, ...pages] : undefined
  }

  ask(question: InsideQuestion): Inside {
    switch (question.type) {
      // The bot itself is changed by the server around this.
      case 'setModel': {
        const { conversationId, agentId, model } = question
        if (conversationId === undefined) return {}
        const conversation = this.#found(conversationId)
        const change: ModelChange = { agentId, model, at: Date.now() }
        const modelChanges = [...(conversation.modelChanges ?? []), change]
        this.#conversations.set(conversationId, { ...conversation, modelChanges })
        return { events: [{ type: 'modelChanges', conversationId, modelChanges }] }
      }
      case 'vote':
      case 'putVote':
      case 'castVote':
      case 'pagePicture':
      case 'conversationSummary':
      case 'putConversationSummary':
      case 'subjectNotes':
      case 'putSubjectNotes':
        return this.#subject.ask(question)
      case 'offered':
        return {
          answer: {
            skills: [
              { id: 'conta', name: 'Ler uma conta', about: 'Tira valor e vencimento da foto', icon: 'book', color: 'green' },
              { id: 'horario', name: 'Achar um horário', about: 'Cruza a agenda de todos', icon: 'globe', color: 'orange' },
              { id: 'traduzir', name: 'Traduzir', about: 'Texto, foto ou áudio', icon: 'sparkle', color: 'blue' },
            ],
            apps: [
              { kind: 'app', id: 'calendar' },
              { kind: 'app', id: 'mail' },
            ],
          },
        }
      case 'room': {
        const [agentId] = this.#found(question.conversationId).agentIds
        return { answer: { agentId, used: 50_000, window: 200_000, memory: 12_000, files: 10_000, summarizes: true } }
      }
      case 'summarizeNow':
        return {}
      case 'pins':
        return { answer: this.#pins(this.#found(question.conversationId)) }
      case 'pin': {
        const conversation = this.#found(question.conversationId)
        const others = (conversation.pins ?? []).filter((id) => id !== question.messageId)
        const messageIds = question.pinned ? [question.messageId, ...others] : others
        this.#conversations.set(conversation.id, { ...conversation, pins: messageIds })
        return { events: [{ type: 'pins', conversationId: conversation.id, messageIds }] }
      }
      case 'askApart': {
        const [agentId = 'nina'] = this.#found(question.conversationId).agentIds
        const answer = { agentId, text: 'Atende por três. O da Bia está na lista, e a primeira consulta não é cobrada.' }
        this.#asides.set(question.id, { conversationId: question.conversationId, question: question.text, ...answer })
        return { answer: new Promise((resolve) => setTimeout(resolve, ASIDE_MS, answer)) }
      }
      case 'keepApart': {
        const aside = this.#asides.get(question.id)
        if (!aside) throw new Refusal('invalid')
        this.#asides.delete(question.id)
        const { conversationId, agentId, text } = aside
        const messages = [said(`${question.id}-q`, Date.now(), aside.question), said(`${question.id}-a`, Date.now(), text, agentId)]
        const conversation = this.#found(conversationId)
        this.#conversations.set(conversationId, { ...conversation, messages: [...conversation.messages, ...messages] })
        return { events: messages.map((message) => ({ type: 'message', conversationId, message })) }
      }
      case 'botRules':
        return { answer: this.#rulesOf(question.agentId) }
      case 'setBotFolders':
        this.#rules.set(question.agentId, { ...this.#rulesOf(question.agentId), folders: question.folders })
        return {}
      case 'noticeChoices': {
        const own = [...this.#rules].filter(([agentId, { about }]) => about !== 'all' || this.#inFull.has(agentId))
        return { answer: own.map(([agentId, { about }]) => ({ agentId, about })) }
      }
      case 'setNoticeChoice':
        this.#rules.set(question.agentId, { ...this.#rulesOf(question.agentId), about: question.about })
        this.#inFull[question.about === 'all' && question.exception ? 'add' : 'delete'](question.agentId)
        return {}
      case 'tables':
        return { answer: this.#tables.map((one) => one.table).filter((table) => table.agentId === question.agentId) }
      case 'table':
        return { answer: this.#table(question.id) }
      case 'putTable': {
        const { id, agentId, name, columns } = question
        const rows = this.#tables.find((one) => one.table.id === id)?.rows ?? []
        const table = { id, agentId, name, columns, changedAt: Date.now(), rows: rows.length }
        this.#tables = [...this.#tables.filter((one) => one.table.id !== id), { table, rows }]
        return { changed: true }
      }
      case 'removeTable':
        this.#tables = this.#tables.filter((one) => one.table.id !== question.id)
        return { changed: true }
      case 'putRows': {
        const { table, rows } = this.#table(question.tableId)
        const next = question.rows.reduce((all, { id = Math.max(0, ...all.map((row) => row.id)) + 1, values }) => {
          const cells = [...(all.find((row) => row.id === id)?.cells ?? table.columns.map(() => null))]
          for (const [place, value] of values) {
            const kind = table.columns[place]?.kind
            cells[place] = value === '' ? null : kind === 'money' ? Math.round(readNumber(String(value))! * 100) : kind === 'yesno' ? value === 'yes' : value
          }
          return replaced(all, { id, cells })
        }, rows)
        return this.#keep(table, next)
      }
      case 'removeRows': {
        const { table, rows } = this.#table(question.tableId)
        return this.#keep(table, question.ids.reduce<TableRow[]>(without, rows))
      }
      case 'tableCsv': {
        const { table, rows } = this.#table(question.id)
        const lines = [table.columns.map((column) => column.name), ...rows.map((row) => row.cells.map((cell) => String(cell ?? '')))]
        return { answer: { name: `${table.name}.csv`, text: lines.map((line) => line.join(';')).join('\r\n') } }
      }
    }
  }

  #found(id: string): Conversation {
    const conversation = this.#conversations.get(id)
    if (!conversation) throw new Refusal('invalid')
    return conversation
  }

  #pins({ pins = [], messages }: Conversation): Pin[] {
    return pins.flatMap((id) => {
      const message = messages.find((one) => one.id === id)
      return message ? [{ messageId: id, agentId: message.agentId, at: message.at, text: PINNED_TEXT[id] ?? message.text }] : []
    })
  }

  #rulesOf(agentId: string): BotRules {
    return this.#rules.get(agentId) ?? { folders: [], about: 'all' }
  }

  #table(id: string): Kept {
    const found = this.#tables.find((one) => one.table.id === id)
    if (!found) throw new Refusal('invalid')
    return found
  }

  #keep(table: BotTable, rows: TableRow[]): Inside {
    this.#tables = this.#tables.map((one) => (one.table.id === table.id ? { table: { ...table, rows: rows.length, changedAt: Date.now() }, rows } : one))
    return { changed: true }
  }
}
