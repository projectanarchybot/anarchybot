/** The teams of the demonstration: the ready ones, and the one of the drawing of the panel. */
import type { Agent, Conversation, ConversationSummary, LivePage, Question, ReadyTeam, TeamBot, Workspace } from '../protocol'
import { at, bot, DAY, models } from './data'

const teamBot = (key: string, shape: Agent['shape'], color: Agent['color'], on = true): TeamBot => ({ key, shape, color, on })
const lead = teamBot('lead', 'petals', 'violet')

export const ready: ReadyTeam[] = [
  {
    key: 'shop',
    icon: 'shoppingBasket',
    color: 'orange',
    bots: [lead, teamBot('service', 'leaf', 'green'), teamBot('orders', 'shield', 'pink'), teamBot('money', 'clover', 'blue'), teamBot('prices', 'burst', 'yellow', false)],
    numbers: ['sales', 'orders', 'waiting', 'stock'],
  },
  {
    key: 'company',
    icon: 'chartColumn',
    color: 'blue',
    bots: [lead, teamBot('sales', 'leaf', 'green'), teamBot('stock', 'shield', 'pink'), teamBot('buying', 'burst', 'yellow'), teamBot('money', 'clover', 'blue')],
    numbers: ['sales', 'cash', 'stock', 'bills'],
  },
  {
    key: 'course',
    icon: 'bookOpen',
    color: 'violet',
    bots: [lead, teamBot('deadlines', 'arch', 'orange'), teamBot('works', 'leaf', 'green'), teamBot('research', 'burst', 'yellow'), teamBot('reading', 'shield', 'pink')],
    numbers: ['exam', 'works', 'reading', 'absences'],
  },
  {
    key: 'home',
    icon: 'house',
    color: 'green',
    bots: [lead, teamBot('shopping', 'shield', 'pink'), teamBot('bills', 'clover', 'blue'), teamBot('school', 'arch', 'orange')],
    numbers: ['shopping', 'bills', 'school', 'chores'],
  },
  {
    key: 'event',
    icon: 'gift',
    color: 'pink',
    bots: [lead, teamBot('guests', 'leaf', 'green'), teamBot('spending', 'clover', 'blue'), teamBot('vendors', 'burst', 'yellow')],
    numbers: ['days', 'guests', 'spent', 'vendors'],
  },
  {
    key: 'content',
    icon: 'camera',
    color: 'yellow',
    bots: [lead, teamBot('ideas', 'burst', 'yellow'), teamBot('script', 'leaf', 'green'), teamBot('publishing', 'shield', 'pink')],
    numbers: ['ideas', 'scripts', 'published', 'next'],
  },
  {
    key: 'works',
    icon: 'wrench',
    color: 'orange',
    bots: [lead, teamBot('stages', 'arch', 'orange'), teamBot('materials', 'shield', 'pink'), teamBot('payments', 'clover', 'blue')],
    numbers: ['stage', 'materials', 'spent', 'next'],
  },
]

/** The day that many days from now, as a page writes it. */
export function inDays(days: number): string {
  const day = new Date(Date.now() + days * DAY)
  return `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}-${String(day.getDate()).padStart(2, '0')}`
}

const agents: Agent[] = [
  bot('lia', 'Lia', 'conduz', 'petals', 'violet'),
  { ...bot('nina', 'Nina', 'prazos', 'arch', 'orange'), freeSince: at(9, 30) },
  bot('ivo', 'Ivo', 'trabalhos', 'leaf', 'green'),
  bot('rui', 'Rui', 'pesquisa', 'burst', 'yellow'),
  bot('dora', 'Dora', 'leituras', 'shield', 'pink'),
]

const summaries: ConversationSummary[] = [
  { id: 'faculdade', title: 'Faculdade', agentIds: ['lia', 'nina', 'ivo', 'rui', 'dora'], latest: '9:41' },
  { id: 'semana', title: 'Revisou a semana', agentIds: ['nina'], latest: '9:30' },
  { id: 'relatorio', title: 'Montando o relatório', agentIds: ['ivo'], latest: '9:20' },
]

export const teamsConversations: Conversation[] = summaries.map(({ id, title, agentIds }) => ({
  id,
  title,
  agentIds,
  hasOlder: false,
  activities: [],
  messages: [{ id: `${id}-1`, agentId: agentIds[0]!, at: at(9, 0), text: title }],
}))

export const teamsWorkspace: Workspace = {
  project: { id: 'casa', name: 'assistant', path: '~/assistant' },
  projects: [],
  models,
  agents,
  conversations: summaries,
  requests: [],
  live: [{ conversationId: 'relatorio', activity: { agentId: 'ivo', state: 'working', writing: true, since: Date.now() } }],
  modes: [{ personId: 'owner', advanced: false, assistantId: 'lia', callsMe: 'Marina' }],
  teams: [{ conversationId: 'faculdade', ready: 'course', icon: 'bookOpen', color: 'violet', pageId: 'painel-faculdade' }],
}

/** The same group as the server tells it to someone from outside: it alone. */
export const guestWorkspace: Workspace = {
  project: { id: 'casa', name: '', path: '' },
  projects: [],
  models,
  agents,
  conversations: summaries.slice(0, 1),
  requests: [],
  live: [],
  me: { id: 'bia', role: 'guest' },
}

const panel = (): LivePage => ({
  id: 'painel-faculdade',
  title: 'Faculdade',
  icon: 'bookOpen',
  agentId: 'lia',
  conversationId: 'faculdade',
  kept: false,
  everybody: false,
  mine: true,
  linkable: false,
  version: 2,
  changedAt: Date.now(),
  blocks: [
    {
      id: 1,
      body: {
        kind: 'numbers',
        items: [
          { label: 'Próxima prova', value: '3 dias', note: 'Cálculo, sexta às 8:00', tone: 'attention' },
          { label: 'Trabalhos abertos', value: '3', note: 'Um vence amanhã', tone: 'urgent' },
          { label: 'Leituras da semana', value: '64%', note: 'No ritmo', tone: 'good' },
          { label: 'Faltas em Física', value: '4 de 15', note: 'Ainda pode faltar 11' },
        ],
      },
    },
    {
      id: 2,
      body: {
        kind: 'alert',
        title: 'O trabalho de História está parado há 5 dias',
        text: 'Rui já separou seis fontes e precisa saber qual tema você quer.',
        bot: 'Rui',
        label: 'Escolher o tema',
        ask: 'Quero escolher o tema do trabalho de História.',
      },
    },
    {
      id: 3,
      body: {
        kind: 'dates',
        title: 'O que vem',
        items: [
          { day: inDays(1), title: 'Entregar o relatório de Física', note: 'Falta a conclusão', bot: 'Ivo' },
          { day: inDays(3), title: 'Prova de Cálculo', note: 'Duas listas para revisar', bot: 'Nina' },
          { day: inDays(6), title: 'Tema do trabalho de História', note: 'Espera você', bot: 'Rui' },
          { day: inDays(9), title: 'Leitura de Sociologia', note: '40 páginas', bot: 'Dora' },
        ],
      },
    },
    {
      id: 4,
      body: {
        kind: 'progress',
        title: 'Estudo da semana',
        items: [
          { label: 'Cálculo', done: 5, of: 8 },
          { label: 'Física', done: 3, of: 4 },
          { label: 'História', done: 1, of: 5 },
        ],
      },
    },
  ],
})

type TeamQuestion = Extract<Question, { type: 'readyTeams' | 'makeTeam' | 'linkTeam' }>

export class DemoTeams {
  /** The panels, each found by the id of its page. */
  #panels = new Map<string, LivePage>()

  constructor(drawing: boolean) {
    if (drawing) this.#panels.set('painel-faculdade', panel())
  }

  panel(id: string): LivePage | undefined {
    return this.#panels.get(id)
  }

  /** What is answered, what changes on the screens, and the conversation a new team brings. */
  ask(question: TeamQuestion, workspace: Workspace): { answer?: unknown; change?: Partial<Workspace>; conversation?: Conversation } {
    const teams = workspace.teams ?? []
    if (question.type === 'readyTeams') return { answer: ready }
    if (question.type === 'linkTeam') {
      return { change: { teams: teams.map((one) => (one.conversationId === question.conversationId ? { ...one, linked: question.linked } : one)) } }
    }
    const { conversationId, messageId, name, greeting, numbers } = question
    const made = question.bots.map(({ agentId, name, role, shape, color }) => bot(agentId, name, role, shape, color))
    const agentIds = made.map((one) => one.id)
    const found = ready.find((one) => one.key === question.ready)
    const pageId = `painel-${conversationId}`
    const team = { conversationId, ready: found?.key, icon: found?.icon ?? 'users', color: found?.color ?? ('violet' as const), pageId }
    this.#panels.set(pageId, {
      ...panel(),
      id: pageId,
      title: name,
      agentId: agentIds[0]!,
      conversationId,
      version: 1,
      blocks: [{ id: 1, body: { kind: 'numbers', items: numbers.map((label) => ({ label, value: '—' })) } }],
    })
    return {
      change: {
        agents: [...workspace.agents, ...made],
        conversations: [{ id: conversationId, title: name, agentIds, latest: name }, ...workspace.conversations],
        teams: [...teams, team],
      },
      conversation: {
        id: conversationId,
        title: name,
        agentIds,
        hasOlder: false,
        activities: [],
        messages: [{ id: messageId, agentId: agentIds[0]!, at: Date.now(), text: greeting }],
      },
    }
  }
}
