/** The conversations of the drawing of what can be done with a message. */
import type { Conversation, LinkCard, Workspace } from '../protocol'
import { at } from './data'
import { dayWorkspace } from './day'

const PAGE_ADDRESS = 'https://pousada.exemplo.com'

export const demoCards: Record<string, LinkCard> = {
  [PAGE_ADDRESS]: { title: 'Pousada do Porto', description: 'Quartos a duas quadras da praia de Boa Viagem' },
}

const HOTELS = `| Hotel | Preço | Distância da praia | Café |
| --- | --- | --- | --- |
| Pousada do Porto | R$ 890 | 200 m | Incluído |
| Hotel da Aurora | R$ 640 | 3 km | R$ 35 por dia |`

const quiet = { hasOlder: false, activities: [] }

export const talkConversations: Conversation[] = [
  {
    ...quiet,
    id: 'viagem',
    title: 'Viagem para Recife',
    agentIds: ['rui'],
    messages: [
      { id: 'v1', at: at(9, 12), text: 'Segue o contrato e as fotos do quarto.' },
      { id: 'v2', agentId: 'rui', at: at(9, 14), text: 'A Pousada do Porto fica mais perto da praia. O Hotel da Aurora é o mais barato.' },
      { id: 'v3', agentId: 'rui', at: at(9, 15), text: HOTELS },
      { id: 'v4', agentId: 'rui', at: at(9, 16), text: `A página da pousada está aqui: ${PAGE_ADDRESS}` },
      { id: 'v5', agentId: 'rui', at: at(9, 20), text: 'Comparei os dois hotéis e deixei a tabela pronta.', next: 'Reserve o mais barato' },
    ],
    trips: [
      { kind: 'left', conversationId: 'passeios', title: 'Passeios em Olinda', at: at(9, 20), after: 'v5' },
      { kind: 'back', conversationId: 'passeios', title: 'Passeios em Olinda', at: at(9, 40), after: 'v5', summary: '3 passeios escolhidos' },
    ],
    attachments: [
      { id: 'contrato', name: 'Contrato do aluguel.pdf', bytes: 214_000, kind: 'other', messageId: 'v1', pages: 12 },
      { id: 'foto-1', name: 'quarto.jpg', bytes: 180_000, kind: 'image', messageId: 'v1' },
      { id: 'foto-2', name: 'varanda.jpg', bytes: 150_000, kind: 'image', messageId: 'v1' },
      { id: 'foto-3', name: 'praia.jpg', bytes: 201_000, kind: 'image', messageId: 'v1' },
    ],
  },
  {
    ...quiet,
    id: 'passeios',
    title: 'Passeios em Olinda',
    agentIds: ['rui'],
    from: { id: 'viagem', title: 'Viagem para Recife' },
    messages: [{ id: 'p1', agentId: 'rui', at: at(9, 40), text: '3 passeios escolhidos' }],
  },
  {
    ...quiet,
    id: 'dentista',
    title: 'Marcou o dentista',
    agentIds: ['nina'],
    messages: [{ id: 'd1', agentId: 'nina', at: at(9, 10), text: 'Marco o dentista na terça, às 10:30?' }],
  },
  {
    ...quiet,
    id: 'precos',
    title: 'Preços da viagem',
    agentIds: ['tobias'],
    messages: [{ id: 'pr1', at: at(9, 30), text: 'Confira os preços.' }],
    activities: [{ agentId: 'tobias', state: 'working', since: Date.now() - 46_000, step: { kind: 'read', target: 'Somando hotel e passagem' } }],
  },
]

export const talkWorkspace: Workspace = {
  ...dayWorkspace,
  conversations: talkConversations.map(({ id, title, agentIds }) => ({ id, title, agentIds, latest: title })),
  groups: [],
  requests: [],
  runs: [],
  live: [],
}
