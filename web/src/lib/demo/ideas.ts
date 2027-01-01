/** What goes under an answer: what was checked, the rows of a split request and a bot asked once. */
import type { Agent, Card, Conversation, Message, SplitRow, Workspace } from '../protocol'
import { at, bot, models, workspace } from './data'

const lia = bot('lia', 'Lia', 'Assistente', 'petals', 'violet')
const dora = bot('dora', 'Dora', 'Compras', 'shield', 'pink')
const nina = bot('nina', 'Nina', 'Agenda', 'arch', 'orange')
const ivo = bot('ivo', 'Ivo', 'Viagens', 'leaf', 'green')
const tobias = bot('tobias', 'Tobias', 'Contas', 'clover', 'blue')
const agents: Agent[] = [lia, dora, nina, ivo, tobias]

const answered = (id: string, asked: string, agentId: string, text: string, card: Card): Message[] => [
  { id: `${id}-1`, at: at(14, 19), text: asked },
  { id: `${id}-2`, at: at(14, 20), agentId, text, card },
]

const of = (id: string, title: string, agentIds: string[], messages: Message[]): Conversation => ({
  id,
  title,
  agentIds,
  messages,
  hasOlder: false,
  activities: [],
})

const PAID: Card = { proof: { checks: ['R$ 184,30, o mesmo valor da conta', 'O site já mostra “Pago”'], paper: 'comprovante' } }

export const ideasConversations: Conversation[] = [
  of('luz', 'Conta de luz', ['dora'], answered('l', 'Paga a conta de luz', 'dora', 'A conta de luz está paga.', PAID)),
  of('capa', 'Loja', ['nina'], answered('c', 'Troca a foto da capa da loja', 'nina', 'Troquei a foto da capa da loja.', { proof: { before: 'antes', after: 'depois' } })),
  of('troca', 'Troca', ['dora'], answered('t', 'Pede a troca na loja', 'dora', 'Mandei o pedido de troca, mas a loja ainda não respondeu.', { proof: { unchecked: true } })),
  of('pedido', 'Semana', ['lia'], answered('p', 'Dentista, ração e o voo de sexta', 'lia', 'Dividi em três:', { split: true })),
  of('grupo', 'Casa', ['lia', 'nina'], answered('g', '@Tobias quando vence o contrato?', 'tobias', 'O contrato vence dia 12. Dá para renovar pelo site.', { once: true })),
]

export const ideasRows: SplitRow[] = [
  { id: 'dentista', title: 'Dentista', agentId: 'nina', stage: 'done', said: 'Quinta, 15:00', conversationId: 'luz' },
  { id: 'racao', title: 'Ração', agentId: 'dora', stage: 'doing', conversationId: 'capa' },
  { id: 'voo', title: 'Voo de sexta', agentId: 'ivo', stage: 'todo', asks: 'De manhã ou à noite?' },
]

export const ideasWorkspace: Workspace = {
  ...workspace,
  models,
  agents,
  requests: [],
  live: [{ conversationId: 'capa', activity: { agentId: 'dora', state: 'working', since: at(14, 20), step: { kind: 'web', target: 'os preços' } } }],
  conversations: ideasConversations.map(({ id, title, agentIds, messages }) => ({ id, title, agentIds, latest: messages.at(-1)!.text })),
}
