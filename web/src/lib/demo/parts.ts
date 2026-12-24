/** The board and the numbers of the approved drawings of a task in parts and of how the bots did. */
import { startOfWeek } from '../../board/board'
import { dateOf } from '../page-format'
import type { Item, Performance, Stage, Workspace } from '../protocol'
import { boardWorkspace, thing } from './board'
import { at, DAY } from './data'

const inDays = (days: number): string => dateOf(Date.now() + days * DAY)
const card = (id: string, title: string, stage: Stage, agentId?: string, more: Partial<Item> = {}): Item =>
  thing(id, title, { stage, agentId, ...more })
const part = (id: string, title: string, stage: Stage, agentId: string, more: Partial<Item> = {}): Item =>
  card(id, title, stage, agentId, { parent: 'festa', ...more })

export const partsItems: Item[] = [
  card('voo', 'Trocar o voo da mamãe', 'todo', undefined, { priority: 'urgent', day: inDays(0) }),
  card('bicicleta', 'Ver preço de bicicleta', 'todo', 'rui', { day: inDays(3) }),
  card('roupas', 'Separar roupas para doar', 'todo', undefined, { day: inDays(2) }),
  card('festa', 'Festa do Théo', 'doing', undefined, { day: inDays(1), progress: { done: 2, total: 5 } }),
  card('precos', 'Conferir preços', 'doing', 'tobias', { conversationId: 'viagem' }),
  card('escola', 'Responder a escola', 'waiting', 'nina', { conversationId: 'escola' }),
  card('dentista', 'Marcar o dentista', 'done', 'nina', { doneAt: at(9, 10) }),
  card('cardapio', 'Cardápio da semana', 'done', 'dora', { doneAt: at(9, 20) }),
  part('dia', 'Escolher o dia', 'done', 'nina', { text: 'Sábado, dia 9' }),
  part('convidados', 'Lista de convidados', 'done', 'ivo', { text: '22 pessoas' }),
  part('salao', 'Preço do salão', 'doing', 'rui', { conversationId: 'salao' }),
  part('comida', 'Comida e bolo', 'doing', 'dora', { conversationId: 'comida' }),
  part('convites', 'Mandar os convites', 'todo', 'ivo', { waitsFor: 'salao' }),
]

export const partsWorkspace = (): Workspace => ({
  ...boardWorkspace,
  live: [
    { conversationId: 'viagem', activity: { agentId: 'tobias', state: 'working', writing: true, since: Date.now() - 46_000 } },
    { conversationId: 'salao', activity: { agentId: 'rui', state: 'working', writing: true, since: Date.now() - 46_000 } },
    { conversationId: 'comida', activity: { agentId: 'dora', state: 'working', writing: true, since: Date.now() - 31_000 } },
  ],
})

const bot = (agentId: string, delivered: number, inTime: number, redone: number, minutes: number, costUsd: number) => ({
  agentId,
  delivered,
  withDay: delivered,
  inTime,
  redone,
  millis: minutes * 60_000,
  costUsd,
  estimated: false,
  line: redone > 1 ? 9 : redone,
})

/** `team` are the bots of the team asked about, which take the place of those of the drawing. */
export function drawnPerformance(team?: string[]): Performance {
  const [ivo = 'ivo', dora = 'dora', tobias = 'tobias', rui = 'rui'] = team ?? []
  return {
    from: startOfWeek(Date.now()),
    bots: [bot(ivo, 18, 18, 0, 4, 1.1), bot(dora, 14, 13, 1, 6, 0.95), bot(tobias, 6, 6, 0, 9, 0.6), bot(rui, 8, 5, 2, 21, 1.55)],
    days: [9, 12, 14, 11, 0, 0, 0],
    today: 3,
    before: 38,
    advice: { busy: rui, free: dora, late: 3, withDay: 8, line: 9, freeLine: 0 },
  }
}
