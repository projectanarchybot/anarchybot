/** The memory of the approved drawing, and what asking about it does in the demo. */
import { Refusal, type FactSubject, type Memory, type MemoryPage, type MemoryQuestion, type Note, type PageFound, type PageVersion, type Proposal } from '../protocol'
import { newId } from '../route'
import { at, yesterday } from './data'
import { DemoKnown } from './known'
import { plain } from './search'
import { replaced, without } from './settings'

type Page = Omit<MemoryPage, 'mentions'> & { versions: PageVersion[] }

const AROUND = 40

const page = (id: string, folder: string, title: string, text: string, more: Partial<Page> = {}): Page => ({
  id,
  folder,
  title,
  text,
  version: 1,
  at: yesterday(17),
  versions: [],
  ...more,
})

const PAYMENT = `O cliente paga pelo Pix ou pelo cartão. O pedido nasce antes da cobrança e leva um identificador único, que nunca muda.

## Cobrar uma vez só

A cobrança usa o identificador do pedido. Se o botão for apertado de novo, o sistema devolve a que já existe.

\`\`\`
let id = pedido.chave_unica();
if let Some(feita) = buscar(&id).await? {
    return Ok(feita);
}
\`\`\`

## Quando dá errado

- Pix sem resposta em 30 segundos: a tela mostra o código para copiar.
- Valor do pedido mudou: a cobrança antiga é cancelada antes da nova.
- Cartão recusado: o pedido continua aberto por 24 horas.`

const demoPages = (): Page[] => [
  page('pagamento', '', 'Como o pagamento funciona', PAYMENT, {
    version: 2,
    agentId: 'nina',
    at: at(14, 41),
    conversation: { id: 'pix', title: 'Pix cobrado em dobro' },
    versions: [{ version: 1, folder: '', title: 'Como o pagamento funciona', text: PAYMENT.split('\n\n## Quando')[0] ?? '', at: yesterday(17) }],
  }),
  page('regras', '', 'Regras do código', 'Sem `unwrap`. Cada erro tem um nome.'),
  page('publicar', '', 'Publicar uma versão', 'Rode os testes antes. Cobranças seguem [[Como o pagamento funciona]].\n\nVer [[Lista de conferência]].'),
  page('sqlite', 'Decisões', 'Por que SQLite', 'Um arquivo só, sem outro programa para cuidar.'),
  page('pix', 'Decisões', 'Pix antes do cartão', 'A maioria paga por Pix: veja [[Como o pagamento funciona]].'),
]

const demoProposals: Proposal[] = [
  {
    id: 'valor',
    agentId: 'nina',
    at: at(14, 45),
    pageId: 'publicar',
    folder: '',
    title: 'Publicar uma versão',
    text: 'O valor do pedido pode mudar até a hora de pagar. Conferir antes de cobrar.',
  },
]

/** The one that waits beside, in the drawing of what is known of the person. */
const drawnProposals = (): Proposal[] => [
  { id: 'cha', agentId: 'lia', at: at(9, 12), folder: '', text: 'Você troca o café por chá depois das 16:00.', subject: 'way', origin: 'guess' },
]

/** What a sentence brought from elsewhere is about, as far as its words say. */
function subjectOf(text: string): FactSubject {
  const words = plain(text)
  if (/cachorro|filh|mae|pai/.test(words)) return 'family'
  if (/carro|casa|mora/.test(words)) return 'home'
  return /gosta|prefere|estuda/.test(words) ? 'way' : 'other'
}

const noted = (agentId: string, count: number): [string, Note[]] => [
  agentId,
  Array.from({ length: count }, (_, index) => ({ id: `${agentId}-${index}`, text: `Nota ${index + 1}: rodar os testes da cobrança.`, at: yesterday(10) })),
]

export class DemoMemory {
  #pages: Page[]
  #proposals: Proposal[]
  #notes: Map<string, Note[]>
  /** What is known of the person, and what they keep. */
  readonly known: DemoKnown

  /** `day` is the scene of the drawing, `ofNina` how many notes Nina has. */
  constructor(empty: boolean, day: boolean, ofNina = 8) {
    this.#pages = empty ? [] : demoPages()
    this.#proposals = empty ? [] : day ? drawnProposals() : demoProposals
    this.known = new DemoKnown(empty, day)
    this.#notes = new Map(empty ? [] : [noted('nina', ofNina), noted('ivo', 5), noted('tobias', 2)])
  }

  get waiting(): number {
    return this.#proposals.length
  }

  /** Each line of what was pasted waits to be reviewed. Says how many came. */
  import(text: string): number {
    const lines = text.split('\n').map((line) => line.replace(/^[\s*•-]+/, '').trim()).filter(Boolean)
    this.#proposals = [
      ...this.#proposals,
      ...lines.map((line) => ({ id: newId(), agentId: 'lia', at: Date.now(), folder: '', text: line, subject: subjectOf(line), origin: 'imported' as const })),
    ]
    return lines.length
  }

  answerImports(keep: boolean): void {
    for (const one of this.#proposals.filter((proposal) => proposal.origin === 'imported')) this.#decide(one.id, keep)
  }

  answer(question: MemoryQuestion): unknown {
    switch (question.type) {
      case 'memory':
        return this.#overview()
      case 'memoryPage':
        return this.#page(question.id)
      case 'putMemoryPage':
        return this.#write(question.page)
      case 'removeMemoryPage':
        this.#pages = without(this.#pages, question.id)
        this.#proposals = this.#proposals.filter((one) => one.pageId !== question.id)
        return
      case 'memoryVersions':
        return this.#kept(question.id).versions
      case 'restoreMemoryVersion': {
        const now = this.#kept(question.id)
        const old = now.versions.find((one) => one.version === question.version)
        if (!old) throw new Refusal('missing')
        return this.#write({ id: now.id, folder: old.folder, title: old.title, text: old.text, version: now.version })
      }
      case 'searchMemory':
        return this.#search(question.text)
      case 'memoryNotes':
        return this.#notes.get(question.agentId) ?? []
      case 'removeMemoryNote':
        for (const [agentId, notes] of this.#notes) this.#notes.set(agentId, without(notes, question.id))
        return
      case 'answerProposal':
        return this.#decide(question.id, question.keep, question.text, question.everyone)
    }
  }

  #overview(): Memory {
    return {
      pages: this.#pages.map(({ id, folder, title }) => ({ id, folder, title })).sort((a, b) => a.folder.localeCompare(b.folder)),
      notes: [...this.#notes].filter(([, notes]) => notes.length > 0).map(([agentId, notes]) => ({ agentId, count: notes.length })),
      proposals: this.#proposals,
    }
  }

  #kept(id: string): Page {
    const found = this.#pages.find((one) => one.id === id)
    if (!found) throw new Refusal('missing')
    return found
  }

  #page(id: string): MemoryPage {
    const { versions: _, ...found } = this.#kept(id)
    const link = `[[${found.title.toLowerCase()}]]`
    const mentions = this.#pages.filter((one) => one.id !== id && one.text.toLowerCase().includes(link)).map(({ id, title }) => ({ id, title }))
    return { ...found, mentions }
  }

  #write(draft: Pick<Page, 'id' | 'folder' | 'title' | 'text' | 'version'>, agentId?: string): MemoryPage {
    const known = this.#pages.find((one) => one.id === draft.id)
    if ((known?.version ?? 0) !== draft.version) throw new Refusal(known ? 'changed' : 'missing')
    const title = draft.title.trim()
    if (this.#pages.some((one) => one.id !== draft.id && one.title.toLowerCase() === title.toLowerCase())) throw new Refusal('taken')
    const versions = known
      ? [
          { version: known.version, folder: known.folder, title: known.title, text: known.text, agentId: known.agentId, at: known.at },
          ...known.versions,
        ]
      : []
    this.#pages = replaced(this.#pages, { ...known, ...draft, title, version: draft.version + 1, agentId, at: Date.now(), versions })
    return this.#page(draft.id)
  }

  #search(text: string): PageFound[] {
    const wanted = plain(text).trim()
    return this.#pages.flatMap(({ id, title, text: written }) => {
      const whole = `${title}\n${written}`
      const start = plain(whole).indexOf(wanted)
      if (start < 0) return []
      const end = start + wanted.length
      const from = Math.max(0, start - AROUND)
      return [{ id, title, before: whole.slice(from, start), match: whole.slice(start, end), after: whole.slice(end, end + AROUND) }]
    })
  }

  #decide(id: string, keep: boolean, text?: string, everyone = true): void {
    const proposal = this.#proposals.find((one) => one.id === id)
    if (!proposal) return
    if (keep) {
      const { agentId, pageId, folder, title } = proposal
      const written = text ?? proposal.text
      if (title === undefined) {
        this.known.learn({ ...proposal, text: written }, everyone)
        const notes = this.#notes.get(agentId) ?? []
        this.#notes.set(agentId, [{ id, text: written, at: Date.now() }, ...notes])
      } else {
        const known = this.#pages.find((one) => one.id === pageId)
        this.#write({ id: known?.id ?? id, folder, title, text: written, version: known?.version ?? 0 }, agentId)
      }
    }
    this.#proposals = without(this.#proposals, id)
  }
}
