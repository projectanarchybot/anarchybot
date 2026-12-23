/** The inns compared and the room about to be booked, as the approved drawing shows them. */
import type { Approval, Conversation, Request, Workspace } from '../protocol'
import { at } from './data'
import { dayWorkspace } from './day'
import { inns } from './watches'

const approval: Approval = {
  id: 'pousada-reservar',
  kind: 'confirm',
  target: 'Reservar',
  reason: 'Reservar a Pousada do Sol?',
  command: 'Datas: 12 a 16 de fevereiro\nPessoas: 2 adultos e 1 criança\nTotal: R$ 1.480,00, pago lá\nDesistir: De graça até 10 de fevereiro',
  expiresAt: Date.now() + 40 * 60_000,
}

const request: Request = {
  conversationId: 'recife',
  projectId: 'casa',
  title: 'Viagem para Recife',
  messageId: 'recife-3',
  agentId: 'lia',
  at: at(9, 15),
  approval,
}

export const bookingConversations: Conversation[] = [
  {
    id: 'recife',
    title: 'Viagem para Recife',
    agentIds: ['lia'],
    hasOlder: false,
    messages: [
      { id: 'recife-1', at: at(9, 11), text: 'Compara três pousadas e reserva a melhor. Quero ficar perto da praia.' },
      {
        id: 'recife-2',
        agentId: 'lia',
        at: at(9, 14),
        text: 'Comparei nove e fiquei com três. A Pousada do Sol fica a duas quadras da praia e tem café da manhã.',
      },
      { id: 'recife-3', agentId: 'lia', at: at(9, 15), text: '', approval },
    ],
    activities: [{ agentId: 'lia', state: 'waiting', since: at(9, 15), messageId: 'recife-3', approval }],
    attachments: [{ ...inns, name: 'Pousadas em Recife.xlsx', made: { ...inns.made!, message: 'recife-2' } }],
  },
]

export const bookingWorkspace: Workspace = {
  ...dayWorkspace,
  agents: dayWorkspace.agents.filter((one) => one.id === 'lia'),
  conversations: [{ id: 'recife', title: 'Viagem para Recife', agentIds: ['lia'], latest: 'Falta só o último botão', waiting: 1 }],
  groups: [],
  requests: [request],
  runs: [],
  live: [],
}
