/** What is watched and what was compared, as the drawings show them. */
import type { Attachment, Conversation, Price, Routine } from '../protocol'
import { at, yesterday } from './data'
import { dayConversations } from './day'
import { routine } from './routines'

const reais = (amount: number): Price => ({ cents: amount * 100, currency: 'BRL' })

const TICKET = { kind: 'price' as const, below: reais(550), subject: 'A passagem', detail: 'Ida 12 e volta 16 de fevereiro' }
const PAGE = 'https://passagens.example/recife'

const watched = (id: string, name: string, agentId: string, more: Partial<Routine>): Routine =>
  routine(id, name, agentId, { kind: 'every', minutes: 360 }, { projectId: 'casa', task: name, onlyNews: true, ...more })

export const drawnWatches = (): Routine[] => [
  watched('passagem', 'Passagem para Recife', 'rui', {
    watch: TICKET,
    check: { when: 'page_changed', of: PAGE },
    state: { price: reais(612), looked: Date.now() },
  }),
  watched('jardinagem', 'Notícias de jardinagem', 'rui', { watch: { kind: 'news', detail: 'Até três por dia' } }),
  watched('natacao', 'Vaga na natação do Théo', 'dora', {
    watch: { kind: 'page', detail: 'Página da escola' },
    check: { when: 'page_changed', of: 'https://escola.example/natacao' },
    state: { looked: Date.now() },
  }),
]

/** The comparison of the inns, as a file a bot made. */
export const inns: Attachment = {
  id: 'pousadas',
  name: 'Pousadas em Recife.csv',
  bytes: 1240,
  kind: 'text',
  made: {
    message: 'olho-2',
    detail: 'Planilha, 9 pousadas com preço e nota',
    sources: ['Pousadas perto da praia', 'Guia de Boa Viagem', 'Notas de quem ficou', 'Preços de fevereiro'].map((title, n) => ({
      title,
      url: `https://exemplo.example/${n + 1}`,
    })),
  },
}

const comparison: Conversation = {
  id: 'viagem',
  title: 'Viagem para Recife',
  agentIds: ['lia', 'rui'],
  hasOlder: false,
  activities: [],
  messages: [
    { id: 'olho-1', at: at(9, 11), text: 'Compara três pousadas. Quero ficar perto da praia.' },
    {
      id: 'olho-2',
      agentId: 'lia',
      at: at(9, 14),
      text: 'Comparei nove e fiquei com três. A Pousada do Sol fica a duas quadras da praia e tem café da manhã.',
    },
    { id: 'olho-3', at: at(9, 30), text: 'Passagem para Recife', routine: 'Passagem para Recife' },
    {
      id: 'olho-4',
      agentId: 'rui',
      at: at(9, 30),
      text: 'Vale ver hoje: esse preço costuma durar pouco.',
      news: { routineId: 'passagem', name: 'Passagem para Recife', watch: TICKET, address: PAGE, before: reais(612), after: reais(534), beforeAt: yesterday(9) },
    },
  ],
  attachments: [inns],
}

export const watchConversations = dayConversations.map((one) => (one.id === comparison.id ? comparison : one))
