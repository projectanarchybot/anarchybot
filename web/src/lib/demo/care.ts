/** Pausing, hiding, retiring and missions as the imitated server does them, and the home they are drawn with. */
import type { Agent, Arrangement, Conversation, FlowRun, Question, Retiring, Workspace } from '../protocol'
import { at, DAY, models } from './data'

const bot = (id: string, name: string, role: string, shape: Agent['shape'], color: Agent['color']): Agent => ({
  id,
  name,
  role,
  engine: 'claude',
  model: 'Sonnet 5.6',
  shape,
  color,
})

export const careAgents: Agent[] = [
  bot('nina', 'Nina', 'Seu assistente', 'arch', 'orange'),
  bot('ivo', 'Ivo', 'Cuida das contas', 'leaf', 'green'),
  bot('dora', 'Dora', 'Planeja a mudança', 'shield', 'pink'),
  bot('lia', 'Lia', 'Lê o e-mail', 'clover', 'blue'),
  bot('tobias', 'Tobias', 'Pesquisa preços', 'clover', 'blue'),
  bot('rui', 'Rui', 'Cuida das compras', 'leaf', 'green'),
]

export const careOrder: Arrangement = { bots: [], groups: [], apps: [], hidden: ['tobias', 'rui'] }

export const move: FlowRun = {
  id: 'mudanca',
  flowId: 'mudanca',
  conversationId: 'mudanca',
  name: 'Mudar de casa',
  state: 'running',
  step: 2,
  waiting: true,
  steps: [
    { agentId: 'dora', title: 'Procurar casas no bairro', task: 'Procure casas.', wait: false, ways: [], state: 'done', doneAt: Date.now() - 2 * DAY },
    { agentId: 'ivo', title: 'Conferir o orçamento', task: 'Confira o orçamento.', wait: false, ways: [], state: 'done', doneAt: Date.now() - DAY },
    { title: 'Escolher a casa', task: 'Escolha a casa.', wait: false, ways: [], state: 'waiting' },
    { agentId: 'lia', title: 'Marcar a visita', task: 'Marque a visita.', wait: false, ways: [], state: 'next' },
  ],
}

export const careConversations: Conversation[] = [
  {
    id: 'mudanca',
    title: 'Mudar de casa',
    agentIds: ['dora'],
    hasOlder: false,
    messages: [{ id: 'mudanca-1', agentId: 'dora', at: at(9, 0), text: 'Separei três casas. Falta você escolher.' }],
    activities: [],
  },
  {
    id: 'promocoes',
    title: 'Promoções no e-mail',
    agentIds: ['lia'],
    hasOlder: false,
    messages: [
      { id: 'promocoes-1', at: at(10, 0), text: 'Por que você arquivou aquilo?' },
      {
        id: 'promocoes-2',
        agentId: 'lia',
        at: at(10, 1),
        text: 'Porque você ligou a automação “Promoções” no dia 3.',
        adjustments: [{ id: 'porque', setting: 'why:automation:promocoes', name: 'Promoções', after: 'Arquiva o que é propaganda', undone: false }],
      },
    ],
    activities: [],
  },
]

export const careWorkspace: Workspace = {
  project: { id: 'casa', name: 'Casa', path: '~/casa' },
  projects: [{ id: 'casa', name: 'Casa', path: '~/casa', conversations: 2 }],
  models,
  agents: careAgents,
  modes: [{ personId: 'owner', advanced: false, assistantId: 'nina' }],
  conversations: [
    { id: 'mudanca', title: 'Mudar de casa', agentIds: ['dora'], latest: 'Dora espera você', waiting: 0 },
    { id: 'promocoes', title: 'Promoções no e-mail', agentIds: ['lia'], latest: 'Lia terminou', waiting: 0 },
  ],
  requests: [],
  live: [],
  runs: [move],
}

type Asked = Extract<
  Question,
  { type: 'pause' | 'pauseRun' | 'hide' | 'retiring' | 'retire' | 'bringBack' | 'changeBots' | 'lineUp' | 'boardLine' }
>

export class DemoCare {
  #line: string[] = []

  ask(question: Asked, workspace: Workspace, order: Arrangement): { answer?: unknown; change?: Partial<Workspace>; order?: Arrangement } {
    const agents = (ids: string[], change: Partial<Agent>) => ({
      change: { agents: workspace.agents.map((one) => (ids.includes(one.id) ? { ...one, ...change } : one)) },
    })
    switch (question.type) {
      case 'pause':
        return agents(question.agentIds, { pausedUntil: question.until })
      case 'pauseRun':
        return { change: { runs: (workspace.runs ?? []).map((run) => (run.id === question.runId ? { ...run, paused: question.paused } : run)) } }
      case 'hide': {
        const others = (order.hidden ?? []).filter((id) => !question.agentIds.includes(id))
        return { order: { ...order, hidden: question.hidden ? [...others, ...question.agentIds] : others } }
      }
      case 'retiring': {
        const heirs = workspace.agents.filter((one) => !one.removed && !one.retired && one.id !== question.agentId)
        const told: Retiring = { routines: 2, heirs: heirs.slice(0, 2).map((one, index) => ({ agentId: one.id, lacks: index ? ['mail'] : [] })) }
        return { answer: told }
      }
      case 'retire':
        return agents([question.agentId], { removed: true, retired: true })
      case 'bringBack':
        return agents([question.agentId], { removed: false, retired: false })
      case 'changeBots':
        return { answer: [] }
      case 'lineUp':
        this.#line = question.ids
        return {}
      case 'boardLine':
        return { answer: this.#line }
    }
  }
}
