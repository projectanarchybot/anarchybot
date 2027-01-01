/** How the made-up server is looked after, with what the drawing shows. */
import { Refusal, type AppAsk, type AppKey, type CareQuestion, type Checkup, type ConnectorUse, type Copies, type Fixing, type Mark, type Restore, type Space, type ToolsInDay } from '../protocol'
import { at, DAY, yesterday } from './data'

const GB = 1_000_000_000

/** The next 30th of January, the whole of the day. */
function endOfKey(): number {
  const end = new Date()
  end.setMonth(0, 30)
  end.setHours(23, 59, 59, 999)
  if (end.getTime() < Date.now()) end.setFullYear(end.getFullYear() + 1)
  return end.getTime()
}

const asks: AppAsk[] = [
  { number: 3, at: at(14, 20), text: 'Resumir as notas da reunião', bot: 'ivo', refused: false, tookMs: 40_000 },
  { number: 2, at: at(11, 5), text: 'Apagar a pasta “Antigos”', bot: 'ivo', refused: true },
  { number: 1, at: at(9, 42), text: 'Conferir um texto', bot: 'ivo', refused: false, tookMs: 60_000 },
]

const fixed: Fixing = {
  running: false,
  tookMs: 9_000,
  found: [
    { part: 'internet', state: 'fine' },
    { part: 'claude', state: 'fixed' },
    { part: 'codex', state: 'needs', why: 'signedOut' },
  ],
}

/** The newest first. */
const marks: Mark[] = [
  { at: at(3, 12), what: 'version', from: at(3, 12) - 20_000, version: '1.4.0', newer: true },
  { at: at(3, 10), what: 'copied', bytes: 412_000_000 },
  { at: yesterday(18) + 47 * 60_000, what: 'out', from: yesterday(18) + 20 * 60_000, why: 'power' },
]

/** How the card of the copy kept elsewhere starts, when the address asks. */
export const COPIES_STARTS = ['off', 'failed', 'kept', 'replaced', 'there', 'refused', 'asked', 'closed'] as const
export type CopiesStart = (typeof COPIES_STARTS)[number]

const bringing = (server: string): Restore => ({ server, keeper: 'Casa', url: `https://${server}`, step: 'waits', done: 0, total: 0 })

export class DemoCare {
  #alone = { on: false, space: false }
  #space: Space = {
    total: 120 * GB,
    used: 38 * GB,
    files: 21 * GB,
    backups: 9 * GB,
    voice: 5 * GB,
    cleanable: 3 * GB,
    extras: [],
    bots: [
      { agentId: 'ivo', bytes: 12 * GB },
      { agentId: 'dora', bytes: 6 * GB },
    ],
  }
  #checkup: Checkup = {
    ok: 11,
    problems: [{ kind: 'backup', days: 3 }],
    server: {
      since: at(8, 5),
      fall: { from: at(7, 40), to: at(8, 5) },
      room: [82 * GB, 120 * GB],
      memory: [3 * GB, 8 * GB],
      working: 2,
      copyAt: yesterday(2),
      unanswered: false,
      figures: false,
    },
  }
  #tools: ToolsInDay = {
    on: true,
    tools: [
      { engine: 'claude', version: '2.1.0', changedAt: at(3, 10) },
      { engine: 'codex', version: '0.148.0', failed: '0.149.0' },
    ],
  }
  #keys: AppKey[] = [
    { id: 'editor', name: 'Editor do trabalho', bots: ['ivo'], until: endOfKey() },
    { id: 'casa', name: 'Servidor de casa', bots: ['dora'] },
  ]
  #uses: ConnectorUse[] = [
    { id: 'github', name: 'GitHub', calls: 42 },
    { id: 'agenda', name: 'Agenda', calls: 0 },
    { id: 'banco', name: 'Banco de teste', calls: 3, limit: 100 },
  ]
  /** As the drawing shows it: sent to another server. */
  #copies: Copies = { sends: true, kind: 'server', address: 'https://loja-marina.exemplo.com', sentAt: at(3, 10), sentBytes: 412_000_000, failed: false, takes: false, server: 'Loja' }

  /** The server chosen was reinstalled: it is another computer until its owner says it is theirs. */
  #replaced: boolean

  /** The one that keeps the copy takes no asking. */
  #closed: boolean

  /** What is being brought to this server from another of the account. */
  #restore: Restore | undefined

  constructor(start?: CopiesStart, installed?: boolean) {
    if (installed) this.#space.extras = [{ key: 'video', bytes: 78_000_000 }]
    this.#replaced = start === 'replaced'
    this.#closed = start === 'closed'
    if (start === 'replaced') this.#copies.failed = true
    if (start === 'off') this.#copies = { sends: false, kind: 'server', address: '', failed: false, takes: false }
    if (start === 'failed') this.#copies.failed = true
    if (start === 'kept') this.#copies = { ...this.#copies, takes: true, keeps: 'Estudio' }
    if (start === 'refused') this.#restore = { ...bringing('casa-marina.exemplo.com'), step: 'failed', failed: 'refused' }
  }
  get alone(): boolean {
    return this.#alone.on
  }

  /** The moment gone back to, which the made-up server only says it took. */
  #went: { at: number; failed: boolean } | undefined

  answer(question: CareQuestion): unknown {
    switch (question.type) {
      case 'answerCard':
        return { extras: this.#space.extras }
      case 'removeExtra':
        this.#space = { ...this.#space, extras: this.#space.extras.filter((one) => one.key !== question.key) }
        return { extras: this.#space.extras }
      case 'setCareAlone':
        this.#alone = { on: question.on, space: question.on && question.space }
        return this.#alone
      case 'careAlone':
        return this.#alone
      case 'cleanSpace':
        this.#space = { ...this.#space, used: this.#space.used - this.#space.cleanable, cleanable: 0 }
        return this.#space
      case 'space':
        return this.#space
      case 'happened':
        return { marks }
      case 'fix':
      case 'fixing':
        return fixed
      case 'goBack':
        this.#went = { at: question.at, failed: false }
        return this.#moments()
      case 'ahead':
        return { at: question.at, messages: 14, files: 2, first: Date.now(), people: 2 }
      case 'downloadCopy':
        return { address: '/own-copy/demo' }
      case 'openCopy':
        return { at: at(3, 10), messages: 14, files: 2, first: Date.now(), people: 1 }
      case 'goBackOpened':
        return this.#moments()
      case 'moments':
        return this.#moments()
      case 'setToolsInDay':
        this.#tools = { ...this.#tools, on: question.on }
        return this.#tools
      case 'toolsInDay':
        return this.#tools
      case 'repair':
        this.#checkup = { ok: this.#checkup.ok + 1, problems: this.#checkup.problems.filter((one) => one.kind !== question.check) }
        return this.#checkup
      case 'checkup':
        return this.#checkup
      case 'setAwayAddress':
        return this.#told({ away: question.address })
      case 'setFigures':
        this.#told({ figures: question.on })
        return { address: 'http://localhost:4317/figures', ...(question.on && { key: 'anb-exemplo-9c1d7b6e4a504f2a' }) }
      case 'makeAppKey': {
        const { name, bots, until } = question
        this.#keys = [...this.#keys, { id: name, name, bots, ...(until !== undefined && { until }) }]
        return { key: 'anb-exemplo-4f2a9c1d7b6e4a50', address: 'http://localhost:4317/mcp' }
      }
      case 'removeAppKey':
        this.#keys = this.#keys.filter((key) => key.id !== question.id)
        return { keys: this.#keys }
      case 'appKeys':
        return { keys: this.#keys }
      case 'appAsks':
        return { asks: question.id === 'editor' ? asks : [] }
      case 'limitConnector':
        this.#uses = this.#uses.map((one) => (one.id === question.id ? { ...one, limit: question.limit } : one))
        return { uses: this.#uses }
      case 'connectorUses':
        return { uses: this.#uses }
      case 'copies':
        return this.#copies
      case 'copyKey':
        return { key: 'exemplo0-exemplo1-exemplo2-exemplo3', address: '' }
      case 'setCopies': {
        const { region, accessKey } = question
        const address = question.address ?? 'https://s3.us-east-005.backblazeb2.com/anarchy-backup-exemplo'
        this.#copies = { ...this.#copies, sends: true, kind: 'bucket', address, region, accessKey, failed: false, server: undefined }
        return this.#copies
      }
      case 'copyToServer': {
        if (this.#replaced && !question.confirmed) throw new Refusal('invalid')
        this.#replaced = false
        const label = question.server.split('-')[0] ?? question.server
        const server = label.charAt(0).toUpperCase() + label.slice(1)
        this.#copies = { ...this.#copies, sends: true, kind: 'server', address: `https://${question.server}`, failed: false, server }
        return this.#copies
      }
      case 'showCopiesKey':
        return { key: 'exemplo0-exemplo1-exemplo2-exemplo3', address: '' }
      case 'stopCopies':
        this.#copies = { ...this.#copies, sends: false }
        return this.#copies
      case 'stopTakingCopies':
        this.#copies = { ...this.#copies, takes: false, keeps: undefined }
        return this.#copies
      case 'lookForCopies':
        if (this.#closed) return { copies: [], silent: [], closed: [{ server: 'loja-marina.exemplo.com', keeper: 'Loja', url: 'https://loja-marina.exemplo.com' }] }
        return { copies: [{ server: 'casa-marina.exemplo.com', keeper: 'Casa', label: 'Reserva', at: at(3, 10) }], silent: ['Estudio'], closed: [] }
      case 'restoreCopy':
        this.#restore = bringing(question.server)
        return { restore: this.#restore }
      case 'restoreState':
        return { restore: this.#restore }
      case 'stopRestore':
        this.#restore = undefined
        return {}
      case 'answerCopyAsk':
        return this.#copies
    }
  }

  #told(change: Partial<NonNullable<Checkup['server']>>): Checkup {
    const server = this.#checkup.server
    if (server) this.#checkup = { ...this.#checkup, server: { ...server, ...change } }
    return this.#checkup
  }

  #moments() {
    return { points: [{ at: at(14, 31), name: 'Viagem' }], earliest: yesterday(0) - 2 * DAY, ...(this.#went && { went: this.#went }) }
  }
}
