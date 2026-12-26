/** The routines of the approved drawing, and what asking about them does in the demo. */
import { runsOn } from '../../routines/day'
import { dateOf } from '../page-format'
import type { RoutineAgenda, RoutineEntry, Home, Routine, RoutineCall, RoutineQuestion, Run } from '../protocol'
import { at, DAY, yesterday } from './data'
import { replaced, without } from './settings'

const monday = (): number => at(9, 0) + (8 - (new Date().getDay() || 7)) * DAY

export const ran = (when: number, status: Run['status'], conversationId: string): Run => ({
  at: when,
  status,
  conversationId,
  messageId: `run-${when}`,
  ...(status === 'done' && { tookMs: 120_000, spentUsd: 0.04 }),
})

export function routine(id: string, name: string, agentId: string, when: Routine['when'], more: Partial<Routine> = {}): Routine {
  const task = 'Rode os testes. Se algum falhar, ache a causa e me diga em três linhas o que mudou desde ontem.'
  return { id, name, agentId, task, on: true, when, zone: 'America/Sao_Paulo', where: 'same', projectId: 'agenda', runs: [], ...more }
}

export const demoRoutines: Routine[] = [
  routine('testes', 'Conferir os testes da noite', 'ivo', { kind: 'clock', days: [1, 2, 3, 4, 5], at: '07:00' }, {
    next: at(7, 0) + DAY,
    runs: [ran(at(7, 0), 'done', 'agenda'), ran(yesterday(7), 'failed', 'agenda'), ran(yesterday(7) - 2 * DAY, 'done', 'agenda')],
  }),
  routine('dependencias', 'Atualizar dependências', 'tobias', { kind: 'clock', days: [1], at: '09:00' }, { next: monday() }),
  routine('erros', 'Ler os erros do sistema', 'nina', { kind: 'every', minutes: 240 }, { next: at(20, 0) }),
  routine('site', 'Erro novo no site', 'dora', { kind: 'call' }),
  routine('resumo', 'Resumo do mês', 'ivo', { kind: 'clock', days: [], at: '08:00', monthDay: 1 }, { on: false }),
]

/** The ones of the day of the drawings, all on. */
export const dayRoutines: Routine[] = (
  [
    ['contas', 'Contas que vencem', 'tobias', '12:00'],
    ['noite', 'Resumo da noite', 'nina', '21:00'],
    ['emails', 'Resumo do e-mail', 'ivo', '08:40'],
    ['mercado', 'Lista do mercado', 'dora', '18:00'],
    ['noticias', 'Notícias da manhã', 'lia', '07:30'],
  ] as const
).map(([id, name, agentId, time]) =>
  routine(id, name, agentId, { kind: 'clock', days: [1, 2, 3, 4, 5], at: time }, { projectId: 'casa', task: name }),
)

/** What the person said of what one learned. */
function answered(list: Routine[], id: string, keep: boolean): Routine[] {
  const found = list.find((one) => one.id === id)
  if (!found?.learned) return list
  return replaced(list, { ...found, learned: keep ? { ...found.learned, notice: false } : undefined })
}

/** The next routines in line, as the first screen lists them. */
export const comingAfter = (list: Routine[]): Home['coming'] =>
  list
    .flatMap(({ on, next, agentId, name }) => (on && next !== undefined ? [{ agentId, name, at: next }] : []))
    .toSorted((a, b) => a.at - b.at)
    .slice(0, 3)

/** The days asked for, with the routines of the demo on their hours: done when past. */
export function calendarOf(list: Routine[], { first, days, chosen }: Extract<RoutineQuestion, { type: 'routineCalendar' }>, now: number): RoutineAgenda {
  const [year = 0, month = 1, day = 1] = first.split('-').map(Number)
  const entries: RoutineEntry[] = []
  const shown = Array.from({ length: days }, (_, ahead) => {
    const date = new Date(year, month - 1, day + ahead)
    const key = dateOf(date.getTime())
    const running = list.filter((one) => one.on && runsOn(one.when, date))
    if (key === chosen) {
      for (const { id, name, agentId, when } of running) {
        if (when.kind !== 'clock') continue
        for (const time of [when.at, ...(when.also ?? [])]) {
          const [hours = 0, minutes = 0] = time.split(':').map(Number)
          const at = new Date(date).setHours(hours, minutes)
          const past = at <= now
          entries.push({ kind: 'routine', id, name, agentId, at, ...(past && { status: 'done', tookMs: 12_000, conversationId: 'agenda' }) })
        }
      }
    }
    return { date: key, agentIds: [...new Set(running.map((one) => one.agentId))] }
  })
  return { days: shown, entries: entries.toSorted((a, b) => a.at - b.at) }
}

export const demoCalls = (now: number): RoutineCall[] => [
  { at: now - 3_600_000, outcome: 'ran', delivery: '4821' },
  { at: now - 7_200_000, outcome: 'repeated' },
  { at: now - DAY, outcome: 'wrongSecret' },
  { at: now - 2 * DAY, outcome: 'skipped' },
]

export type ChangingRoutines = Exclude<RoutineQuestion, { type: 'routineCalendar' | 'routineCalls' | 'routineFolders' }>

export function changeRoutines(list: Routine[], question: ChangingRoutines): Routine[] {
  if (question.type === 'routines') return list
  if (question.type === 'removeRoutine') return without(list, question.id)
  if (question.type === 'answerRecipe') return answered(list, question.id, question.keep)
  if (question.type === 'runRoutine') {
    return list.map((one) => (one.id === question.id ? { ...one, runs: [ran(Date.now(), 'running', 'agenda'), ...one.runs] } : one))
  }
  const { routine: plan } = question
  const known = list.find((one) => one.id === plan.id)
  return replaced(list, { projectId: 'agenda', runs: [], ...known, ...plan })
}
