/** The drawing of a routine that learned to run without its bot: one of each moment of it. */
import type { Conversation, RoutineLearned, Routine, Workspace } from '../protocol'
import { at, DAY } from './data'
import { dayConversations, dayWorkspace } from './day'
import { ran, routine } from './routines'

const NAME = 'Preço da passagem'

const learned = (state: RoutineLearned['state'], more: Partial<RoutineLearned> = {}): RoutineLearned => {
  const today = new Date()
  const month = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, '0')}`
  return { state, checks: [], free: 0, called: 0, month, monthFree: 0, notice: false, page: true, ...more }
}

const hourly = (id: string, name: string, state: RoutineLearned): Routine =>
  routine(id, name, 'rui', { kind: 'every', minutes: 60 }, {
    projectId: 'casa',
    task: name,
    next: at(14, 0),
    runs: [ran(at(13, 0), 'done', 'passagem')],
    learned: state,
  })

export const learnedRoutines = (): Routine[] => [
  {
    ...hourly('passagem', NAME, learned('active', { free: 212, called: 3, monthFree: 38, costUsd: 0.05, checkAt: at(9, 0) + 7 * DAY, notice: true })),
    conversationId: 'passagem',
  },
  hourly('hotel', 'Preço do hotel', learned('trial', { checks: [{ at: at(12, 0), same: true }, { at: at(13, 0), same: true }] })),
  hourly('feira', 'Preço da feira', learned('left')),
]

const fare: Conversation = {
  id: 'passagem',
  title: NAME,
  agentIds: ['rui'],
  hasOlder: false,
  activities: [],
  messages: [
    { id: 'aviso-1', at: at(13, 0), text: 'Veja o preço da passagem para Recife.', routine: NAME },
    { id: 'aviso-2', agentId: 'rui', at: at(13, 1), text: 'A passagem de ida e volta está R$ 612.' },
  ],
}

export const learnedConversations: Conversation[] = [fare, ...dayConversations]

export const learnedWorkspace: Workspace = {
  ...dayWorkspace,
  conversations: [{ id: fare.id, title: fare.title, agentIds: fare.agentIds, latest: 'A passagem de ida e volta está R$ 612.' }, ...dayWorkspace.conversations],
}
