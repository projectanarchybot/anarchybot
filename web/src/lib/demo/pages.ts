/** The pages of the demonstration, with the data of the approved drawings. */
import type { Agent, Arrangement, BlockBody, Conversation, LivePage, LivePageQuestion, Made, Workspace } from '../protocol'
import { at, DAY, workspace, yesterday } from './data'

const agents: Agent[] = [
  { id: 'rui', name: 'Rui', role: 'Planeja viagens', engine: 'claude', model: 'Sonnet 5.6', shape: 'burst', color: 'yellow' },
  { id: 'nina', name: 'Nina', role: 'Ajuda nos estudos', engine: 'claude', model: 'Sonnet 5.6', shape: 'leaf', color: 'violet' },
  { id: 'dora', name: 'Dora', role: 'Cuida da casa', engine: 'claude', model: 'Sonnet 5.6', shape: 'shield', color: 'pink' },
  { id: 'tobias', name: 'Tobias', role: 'Cuida das contas', engine: 'claude', model: 'Sonnet 5.6', shape: 'clover', color: 'blue' },
]

const conversation = (id: string, title: string, agentId: string, asked: string, said: string, shows: string): Conversation => ({
  id,
  title,
  agentIds: [agentId],
  hasOlder: false,
  activities: [],
  messages: [
    { id: `${id}-1`, at: at(9, 0), text: asked },
    { id: `${id}-2`, agentId, at: at(9, 1), text: said, adjustments: [{ id: shows, setting: 'page', undone: false }] },
  ],
})

export const pagesConversations: Conversation[] = [
  conversation('casa', 'Compras da casa', 'dora', 'Me ajuda com a lista da semana?', 'O que falta em casa para a semana?', 'falta'),
  conversation('luz', 'Conta de luz', 'tobias', 'A luz está mais cara?', 'A luz subiu desde setembro:', 'conta'),
]

export const pagesWorkspace: Workspace = {
  project: workspace.project,
  projects: workspace.projects,
  models: workspace.models,
  modes: [{ personId: 'owner', advanced: false, assistantId: 'rui' }],
  agents,
  conversations: pagesConversations.map(({ id, title, agentIds }) => ({ id, title, agentIds, latest: title })),
  requests: [],
  live: [],
  pagesRev: 0,
}

type Kept = Omit<LivePage, 'mine' | 'linkable' | 'version' | 'everybody' | 'kept' | 'blocks'> & { kept?: false; blocks: BlockBody[] }

const page = ({ blocks, kept, ...rest }: Kept): LivePage => ({
  ...rest,
  version: 1,
  kept: kept ?? true,
  everybody: false,
  mine: true,
  linkable: true,
  blocks: blocks.map((body, index) => ({ id: index + 1, body })),
})

const simple = (id: string, title: string, icon: string, agentId: string, changedAt: number, text: string): LivePage =>
  page({ id, title, icon, agentId, changedAt, blocks: [{ kind: 'text', text }] })

const drawn = (): LivePage[] => [
  page({
    id: 'viagem',
    title: 'Viagem para Recife',
    icon: 'plane',
    agentId: 'rui',
    changedAt: at(9, 14),
    blocks: [
      {
        kind: 'numbers',
        items: [
          { label: 'Total previsto', value: 'R$ 1.862', note: 'Cabe em R$ 2.000', tone: 'good' },
          { label: 'Já pago', value: 'R$ 640', note: 'Hotel da Aurora' },
          { label: 'Falta decidir', value: '2 coisas', note: 'Traslado e passeio', tone: 'attention' },
        ],
      },
      { kind: 'chart', title: 'Para onde vai o dinheiro', unit: 'R$', points: [['Passagem', 842], ['Hotel', 640], ['Comida', 260], ['Traslado', 120]] },
      {
        kind: 'checklist',
        title: 'Falta fazer',
        items: [
          { text: 'Comprar as passagens', done: true },
          { text: 'Pagar o hotel', done: true },
          { text: 'Escolher o traslado', done: false },
          { text: 'Fechar o passeio de Olinda', done: false },
        ],
      },
      {
        kind: 'table',
        title: 'Dias',
        columns: ['Dia', 'Manhã', 'Tarde', 'Gasto'],
        rows: [
          ['Sábado, 27', 'Voo 8:40', 'Boa Viagem', 'R$ 210'],
          ['Domingo, 28', 'Olinda', 'Alto da Sé', 'R$ 160'],
          ['Segunda, 29', 'Praia', 'Voo 17:20', 'R$ 90'],
        ],
      },
      {
        kind: 'button',
        label: 'Atualizar preços',
        does: 'Rui procura os preços de novo',
        ask: 'Procure de novo os preços da viagem para Recife.',
        question: 'Atualizar os preços?',
        minutes: 2,
      },
    ],
  }),
  simple('estudo', 'Plano de estudo', 'bookOpen', 'nina', yesterday(18), 'Três tardes por semana.'),
  simple('thor', 'Vacinas do Thor', 'pill', 'dora', at(10, 0) - 10 * DAY, 'A próxima é em março.'),
  simple('gastos', 'Gastos de dezembro', 'wallet', 'tobias', at(7, 0), 'Atualizada todo dia cedo.'),
  page({
    id: 'falta',
    title: '',
    icon: 'fileText',
    agentId: 'dora',
    conversationId: 'casa',
    changedAt: at(9, 1),
    kept: false,
    blocks: [
      {
        kind: 'checklist',
        items: [
          { text: 'Leite', done: true },
          { text: 'Ração do Thor', done: true },
          { text: 'Café', done: false },
          { text: 'Sabão em pó', done: false },
        ],
      },
    ],
  }),
  page({
    id: 'conta',
    title: '',
    icon: 'fileText',
    agentId: 'tobias',
    conversationId: 'luz',
    changedAt: at(9, 1),
    kept: false,
    blocks: [{ kind: 'chart', title: 'Conta de luz', unit: 'R$', points: [['Set', 148], ['Out', 162], ['Nov', 196], ['Dez', 231]] }],
  }),
]

const files = (): Made[] => [
  { id: 'casa/hoteis.md', kind: 'text', title: 'Hotéis comparados', at: at(8, 0), conversationId: 'casa' },
  { id: 'casa/roteiro.md', kind: 'text', title: 'Roteiro de Olinda', at: yesterday(11), conversationId: 'casa' },
  { id: 'casa/mapa.png', kind: 'photo', title: 'Mapa dos bairros', at: yesterday(10), conversationId: 'casa' },
]

export const pagesOrder: Arrangement = { bots: [], groups: [], apps: [], made: ['viagem'] }

export class DemoPages {
  #pages: LivePage[]
  /** What each page was before its last change. */
  #before = new Map<string, LivePage>()

  constructor(drawing: boolean) {
    this.#pages = drawing ? drawn() : []
  }

  /** What is answered, and whether the screens have to ask again. */
  ask(question: LivePageQuestion): { answer?: unknown; changed?: true } {
    if (question.type === 'livePages') {
      const kept = this.#pages.filter((one) => one.kept)
      return { answer: kept.map(({ id, title, icon, agentId, changedAt, mine }) => ({ id, title, icon, agentId, changedAt, mine })) }
    }
    if (question.type === 'madeBy') {
      const made = this.#pages
        .filter((one) => one.kept && one.agentId === question.agentId)
        .map(({ id, title, icon, changedAt }): Made => ({ id, kind: 'page', title, icon, at: changedAt }))
      return { answer: question.agentId === 'rui' && made.length > 0 ? [...made, ...files()] : made }
    }
    const found = this.#pages.find((one) => one.id === question.id)
    if (!found) throw new Error('page not found')
    switch (question.type) {
      case 'livePage':
        return { answer: found }
      case 'removePage':
        this.#pages = this.#pages.filter((one) => one !== found)
        return { changed: true }
      case 'restorePage':
        this.#put(this.#before.get(found.id) ?? found)
        return { changed: true }
      case 'keepPage':
        this.#put({ ...found, kept: true, title: found.blocks.map(({ body }) => ('title' in body ? body.title : ''))[0] ?? '' })
        return { changed: true }
      case 'sharePage':
        this.#put({ ...found, everybody: question.everybody })
        return { changed: true }
      case 'tickPage': {
        const blocks = found.blocks.map((block) =>
          block.id === question.block && block.body.kind === 'checklist'
            ? { ...block, body: { ...block.body, items: block.body.items.map((item, at) => (at === question.item ? { ...item, done: question.done } : item)) } }
            : block,
        )
        this.#put({ ...found, blocks })
        return { changed: true }
      }
      case 'linkPage': {
        const password = question.password === undefined ? (found.link?.password ?? false) : question.password !== ''
        this.#put({ ...found, link: { until: Date.now() + question.days * DAY, password } })
        return { answer: found.link ? undefined : `${location.origin}/p/demo`, changed: true }
      }
      case 'unlinkPage':
        this.#put({ ...found, link: undefined })
        return { changed: true }
    }
  }

  #put(next: LivePage): void {
    this.#before.set(next.id, this.#pages.find((one) => one.id === next.id)!)
    this.#pages = this.#pages.map((one) => (one.id === next.id ? next : one))
  }
}
