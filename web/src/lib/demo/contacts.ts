/** The bots by subject and what is left to read, as their drawings show them. */
import type { Agent, Arrangement, Conversation, ConversationSummary, Workspace } from '../protocol'
import { at, models } from './data'

const bot = (id: string, name: string, shape: Agent['shape'], color: Agent['color'], freeSince?: number): Agent => ({
  id,
  name,
  role: '',
  shape,
  color,
  freeSince,
  engine: 'claude',
  model: 'Sonnet 5.6',
})

const summaries: ConversationSummary[] = [
  { id: 'compras', title: 'Montando a lista', agentIds: ['dora'], latest: '9:41' },
  { id: 'contas', title: 'Contas em dia', agentIds: ['tobias'], latest: '8:10' },
  { id: 'email', title: 'Resumo do e-mail', agentIds: ['ivo'], latest: '9:32', waiting: 1 },
  { id: 'hoteis', title: 'Hotéis em Recife', agentIds: ['rui'], latest: '8:00' },
]

export const contactsConversations: Conversation[] = summaries.map(({ id, title, agentIds }) => ({
  id,
  title,
  agentIds,
  hasOlder: false,
  messages: [{ id: `${id}-1`, at: at(8, 0), text: title }],
  activities: [],
}))

export const contactsWorkspace: Workspace = {
  project: { id: 'casa', name: 'assistant', path: '~/assistant' },
  projects: [],
  models,
  agents: [
    bot('lia', 'Lia', 'petals', 'violet'),
    bot('dora', 'Dora', 'shield', 'pink'),
    bot('tobias', 'Tobias', 'clover', 'blue', at(8, 10)),
    bot('ivo', 'Ivo', 'leaf', 'green'),
    bot('rui', 'Rui', 'burst', 'yellow'),
  ],
  modes: [{ personId: 'owner', advanced: false, assistantId: 'lia', callsMe: 'Marina' }],
  folders: [
    { id: 'casa', projectId: 'casa', name: 'Casa' },
    { id: 'trabalho', projectId: 'casa', name: 'Trabalho' },
  ],
  conversations: summaries,
  requests: [
    {
      conversationId: 'email',
      projectId: 'casa',
      title: 'Resumo do e-mail',
      messageId: 'email-1',
      agentId: 'ivo',
      at: at(9, 32),
      approval: { id: 'email-send', kind: 'press', target: 'Para a escola do Théo', expiresAt: Date.now() + 40 * 60_000 },
    },
  ],
  live: [{ conversationId: 'compras', activity: { agentId: 'dora', state: 'working', writing: true, since: Date.now() - 20_000 } }],
}

export const contactsOrder: Arrangement = {
  bots: [],
  groups: [],
  apps: [],
  unread: ['email', 'hoteis'],
  shelved: [
    { id: 'dora', folder: 'casa' },
    { id: 'tobias', folder: 'casa' },
    { id: 'ivo', folder: 'trabalho' },
    { id: 'rui', folder: 'trabalho' },
  ],
}
