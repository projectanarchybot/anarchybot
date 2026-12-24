/** What the approved drawings say is known of the person, what they keep, and what asking about it does in the demo. */
import { dateOf } from '../page-format'
import { PIN_ROOM, Refusal, type Fact, type Finding, type FindingSide, type Item, type ItemQuestion, type KeptFile, type KnownQuestion, type MemoryQuestion, type Proposal, type TidyEvery } from '../protocol'
import { newId } from '../route'
import { thing } from './board'
import { DAY } from './data'
import { replaced, without } from './settings'

/** A moment of the month that was `months` before this one. */
function monthsAgo(months: number): number {
  const moment = new Date()
  moment.setMonth(moment.getMonth() - months, 10)
  return moment.getTime()
}

const fact = (id: string, text: string, subject: Fact['subject'], more: Partial<Fact> = {}): Fact => ({
  id,
  agentId: 'lia',
  text,
  subject,
  origin: 'told',
  confirmed: true,
  pinned: false,
  everyone: true,
  shared: false,
  archived: false,
  at: monthsAgo(1),
  usedAt: Date.now(),
  ...more,
})

/** What went with the answer of the drawing of "Lembrou". */
export const carFacts = (): Fact[] => [
  fact('oficina', 'O carro é um Corolla e vai na oficina da Rua das Acácias', 'home', { at: new Date(new Date().getFullYear(), 2, 3).getTime() }),
  fact('busca', 'Busca o Théo às 12:00 nas quintas', 'family', { agentId: 'nina', origin: 'guess', confirmed: false }),
]

const demoFacts = (): Fact[] => [
  fact('theo', 'Théo é seu filho e tem alergia a amendoim', 'family', { pinned: true, at: monthsAgo(2) }),
  fact('helena', 'Sua mãe, Helena, faz aniversário em 28 de dezembro', 'family', { origin: 'calendar', at: monthsAgo(3) }),
  fact('cedo', 'Não gosta de compromisso antes das 10:00', 'way'),
  fact('praia', 'Prefere hotel perto da praia', 'way', {
    agentId: 'rui',
    origin: 'guess',
    confirmed: false,
    conversation: { id: 'viagem', title: 'Viagem para Recife' },
  }),
  fact('recife', 'Mora em Recife', 'home', { origin: 'correction', former: { text: 'Morava em Santos', since: monthsAgo(9), until: monthsAgo(2) } }),
  fact('faxina', 'A faxina é às quintas', 'home', { at: monthsAgo(4) }),
  fact('relatorio', 'O relatório do mês sai no dia 23', 'work', { origin: 'correction' }),
  fact('violao', 'Queria aprender violão', 'way', { archived: true, usedAt: monthsAgo(9) }),
  fact('ingles', 'Fazia inglês às terças', 'work', { archived: true, usedAt: monthsAgo(8) }),
]

const side = (text: string, months: number, more: Partial<FindingSide> = {}): FindingSide => ({
  text,
  noteId: text,
  agentId: 'lia',
  origin: 'told',
  at: monthsAgo(months),
  ...more,
})

const clash = (): Finding => ({
  id: 'manha',
  kind: 'clash',
  one: side('Reunião só de manhã', 7),
  other: side('Manhã livre para estudar', 1),
  suggestion: '',
})

const repeated = (): Finding => ({
  id: 'curtas',
  kind: 'repeated',
  one: side('Prefere respostas curtas', 2),
  other: side('Gosta de resposta direta', 1, { origin: 'correction' }),
  suggestion: 'Prefere respostas curtas e diretas',
})

/** The next time a day of the year comes. */
function next(month: number, day: number): string {
  const now = new Date()
  const there = new Date(now.getFullYear(), month, day)
  if (there.getTime() < now.getTime()) there.setFullYear(there.getFullYear() + 1)
  return dateOf(there.getTime())
}

const paper = (id: string, title: string, data: Item['data'] = {}): Item => thing(id, title, { kind: 'document', owner: 'owner', data })

const fileOf = (itemId: string, name: string, extension: string, kind: KeptFile['kind'], bytes: number): KeptFile => ({
  itemId,
  name,
  extension,
  kind,
  bytes,
})

const written = (id: string, title: string, daysBack: number): Item =>
  thing(id, title, { kind: 'diary', owner: 'owner', day: dateOf(Date.now() - daysBack * DAY) })

type Asked = KnownQuestion | Extract<MemoryQuestion, { type: 'removeMemoryNote' }> | Extract<ItemQuestion, { type: 'revealItemField' }>

export class DemoKnown {
  #facts: Fact[]
  #findings: Finding[]
  #documents: Item[]
  #files: KeptFile[]
  #diary: Item[]
  /** The sentences forgotten here, which can come back. */
  #gone = new Map<string, Fact>()
  #tidyEvery: TidyEvery = 'week'

  /** `day` is the scene of the drawing, which has one question beside. */
  constructor(empty: boolean, day: boolean) {
    this.#facts = empty ? [] : demoFacts()
    this.#findings = empty ? [] : day ? [clash()] : [clash(), repeated()]
    this.#documents = empty
      ? []
      : [
          paper('identidade', 'Identidade', { number: { ends: '1234' } }),
          paper('carro', 'Documento do carro', { expires: next(2, 3) }),
          paper('aluguel', 'Contrato do aluguel'),
        ]
    this.#files = empty
      ? []
      : [fileOf('carro', 'documento-do-carro.pdf', 'pdf', 'other', 84_000), fileOf('aluguel', 'contrato-do-aluguel.pdf', 'pdf', 'other', 120_000)]
    this.#diary = empty ? [] : [written('jantar', 'Dia cheio, mas o jantar valeu', 1), written('dente', 'Théo perdeu um dente', 2)]
  }

  /** The things of these kinds are kept here, with what is known. */
  items(kind: string | undefined): Item[] | undefined {
    if (kind === 'document') return this.#documents
    return kind === 'diary' ? this.#diary : undefined
  }

  answer(question: Asked): unknown {
    switch (question.type) {
      case 'facts':
        return question.page ? [] : this.#facts.filter((one) => one.archived === (question.archived ?? false))
      case 'correctFact':
        return this.#correct(question.id, question.text, question.subject, question.until)
      case 'pinFact':
        return this.#pin(question.id, question.pinned)
      case 'confirmFact':
        return this.#change(question.id, { confirmed: true })
      case 'restoreFact':
        return this.#restore(question.id)
      case 'removeMemoryNote':
        return this.#forget(question.id)
      case 'factHistory': {
        const former = this.#facts.find((one) => one.id === question.id)?.former
        return former ? [former] : []
      }
      case 'memoryFindings':
        return { list: this.#findings, every: this.#tidyEvery }
      case 'setTidying':
        this.#tidyEvery = question.every
        return undefined
      case 'answerFinding':
        return this.#decide(question.id, question.verdict)
      case 'documentFiles':
        return this.#files
      case 'revealItemField':
        if (question.id !== 'identidade') throw new Refusal('missing')
        return '00.000.001-234'
    }
  }

  /** Sentences of one scene, on top of the usual ones. */
  add(facts: Fact[]): void {
    this.#facts = [...facts, ...this.#facts]
  }

  /** What the person accepted becomes a sentence they know. */
  learn({ id, agentId, text, subject = 'other', origin = 'told' }: Proposal, everyone: boolean): void {
    this.#facts = [fact(id, text, subject, { agentId, origin, everyone, at: Date.now() }), ...this.#facts]
  }

  keep(file: File): Item {
    const id = newId()
    const extension = file.name.split('.').pop()?.toLowerCase() ?? ''
    const added = paper(id, file.name.replace(/\.[^.]*$/, ''))
    this.#documents = [...this.#documents, added]
    this.#files = [...this.#files, fileOf(id, file.name, extension, file.type.startsWith('image/') ? 'image' : 'other', file.size)]
    return added
  }

  #found(id: string): Fact {
    const found = this.#facts.find((one) => one.id === id)
    if (!found) throw new Refusal('missing')
    return found
  }

  #change(id: string, more: Partial<Fact>): void {
    this.#facts = replaced(this.#facts, { ...this.#found(id), ...more })
  }

  #correct(id: string, text: string, subject?: Fact['subject'], until = this.#found(id).until): void {
    const before = this.#found(id)
    const former = text === before.text ? before.former : { text: before.text, since: before.at, until: Date.now() }
    this.#change(id, { text, subject: subject ?? before.subject, until: until || undefined, former, origin: 'correction', confirmed: true, at: Date.now() })
  }

  #pin(id: string, pinned: boolean): void {
    const taken = this.#facts.reduce((sum, one) => sum + (one.pinned && one.id !== id ? [...one.text].length : 0), 0)
    if (pinned && taken + [...this.#found(id).text].length > PIN_ROOM) throw new Refusal('invalid')
    this.#change(id, { pinned })
  }

  #forget(id: string): void {
    const found = this.#facts.find((one) => one.id === id)
    if (!found) return
    this.#gone.set(id, found)
    this.#facts = without(this.#facts, id)
  }

  #restore(id: string): void {
    const gone = this.#gone.get(id)
    if (gone) {
      this.#gone.delete(id)
      this.#facts = [gone, ...this.#facts]
    } else this.#change(id, { archived: false, usedAt: Date.now() })
  }

  #decide(id: string, verdict: 'join' | 'one' | 'other' | 'neither'): void {
    const finding = this.#findings.find((one) => one.id === id)
    if (!finding) return
    this.#findings = without(this.#findings, id)
    if (verdict === 'neither') return
    const holds = verdict === 'join' ? finding.suggestion : finding[verdict].text
    this.learn({ id, agentId: 'lia', at: Date.now(), folder: '', text: holds, subject: 'way' }, true)
  }
}
