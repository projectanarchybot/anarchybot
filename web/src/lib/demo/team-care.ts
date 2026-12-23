/** Pausing, hiding, retiring and missions as the imitated server does them, and the home they are drawn with. */
import type { Agent, Arrangement, TeamCareQuestion, Conversation, FlowRun, Retiring, Workspace } from '../protocol'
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

export const teamCareAgents: Agent[] = [
  bot('nina', 'Nina', 'Agenda e lembretes', 'arch', 'orange'),
  bot('tobias', 'Tobias', 'Contas e gastos', 'clover', 'blue'),
  bot('ivo', 'Ivo', 'E-mail e mensagens', 'leaf', 'green'),
  bot('dora', 'Dora', 'Casa e compras', 'shield', 'pink'),
  bot('lia', 'Lia', 'Estudos', 'clover', 'violet'),
  bot('rui', 'Rui', 'Procura casa', 'leaf', 'yellow'),
]

export const teamCareOrder: Arrangement = { bots: [], groups: [], apps: [], hidden: ['tobias', 'rui'] }

export const move: FlowRun = {
  id: 'mudanca',
  flowId: 'mudanca',
  conversationId: 'mudanca',
  name: 'Mudar de casa',
  state: 'running',
  step: 2,
  waiting: true,
  steps: [
    { agentId: 'rui', title: 'Procurar bairros', task: 'Procure bairros.', wait: false, ways: [], state: 'done', doneAt: Date.now() - 4 * DAY },
    { title: 'Visitar três casas', task: 'Visite três casas.', wait: false, ways: [], state: 'done', doneAt: Date.now() - 2 * DAY },
    { title: 'Escolher a casa', task: 'Escolha a casa.', wait: false, ways: [], state: 'waiting' },
    { agentId: 'tobias', title: 'Juntar os papéis', task: 'Junte os papéis.', wait: false, ways: [], state: 'next' },
    { agentId: 'nina', title: 'Marcar o caminhão', task: 'Marque o caminhão.', wait: false, ways: [], state: 'next' },
  ],
}

export const teamCareConversations: Conversation[] = [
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
    agentIds: ['ivo'],
    hasOlder: false,
    messages: [
      { id: 'promocoes-1', at: at(9, 39), text: 'Por que arquivou esse e-mail?' },
      {
        id: 'promocoes-2',
        agentId: 'ivo',
        at: at(9, 40),
        text: 'Porque você ligou a automação “Promoções” no dia 3.',
        adjustments: [{ id: 'porque', setting: 'why:automation:promocoes', name: 'Promoções', after: 'Arquiva o que é propaganda', undone: false }],
      },
    ],
    activities: [],
  },
]

export const teamCareWorkspace: Workspace = {
  project: { id: 'casa', name: 'Casa', path: '~/casa' },
  projects: [{ id: 'casa', name: 'Casa', path: '~/casa', conversations: 2 }],
  models,
  agents: teamCareAgents,
  modes: [{ personId: 'owner', advanced: false, assistantId: 'nina' }],
  conversations: [
    { id: 'mudanca', title: 'Mudar de casa', agentIds: ['dora'], folderId: 'casa', latest: 'Dora espera você', waiting: 0 },
    { id: 'promocoes', title: 'Promoções no e-mail', agentIds: ['ivo'], latest: 'Ivo terminou', waiting: 0 },
  ],
  folders: [{ id: 'casa', projectId: 'casa', name: 'Casa' }],
  requests: [],
  // One at work, so that pausing has something to tell of.
  live: [{ conversationId: 'precos', activity: { agentId: 'tobias', state: 'working', since: Date.now() } }],
  runs: [move],
}

export class DemoTeamCare {
  #line: string[] = []

  ask(question: TeamCareQuestion, workspace: Workspace, order: Arrangement): { answer?: unknown; change?: Partial<Workspace>; order?: Arrangement } {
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
        return agents([question.agentId], { removed: undefined, retired: undefined })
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
