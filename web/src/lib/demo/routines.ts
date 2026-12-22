/** The routines of the approved drawing, and what asking about them does in the demo. */
import type { Home, Routine, RoutineQuestion, Run } from '../protocol'
import { at, DAY, yesterday } from './data'
import { replaced, without } from './settings'

const monday = (): number => at(9, 0) + (8 - (new Date().getDay() || 7)) * DAY

const ran = (when: number, status: Run['status'], conversationId: string): Run => ({
  at: when,
  status,
  conversationId,
  messageId: `run-${when}`,
  ...(status === 'done' && { tookMs: 120_000, spentUsd: 0.04 }),
})

function routine(id: string, name: string, agentId: string, when: Routine['when'], more: Partial<Routine> = {}): Routine {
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

/** The next routines in line, as the first screen lists them. */
export const comingAfter = (list: Routine[]): Home['coming'] =>
  list
    .flatMap(({ on, next, agentId, name }) => (on && next !== undefined ? [{ agentId, name, at: next }] : []))
    .toSorted((a, b) => a.at - b.at)
    .slice(0, 3)

export function changeRoutines(list: Routine[], question: RoutineQuestion): Routine[] {
  if (question.type === 'routines') return list
  if (question.type === 'removeRoutine') return without(list, question.id)
  if (question.type === 'runRoutine') {
    return list.map((one) => (one.id === question.id ? { ...one, runs: [ran(Date.now(), 'running', 'agenda'), ...one.runs] } : one))
  }
  const { routine: plan } = question
  const known = list.find((one) => one.id === plan.id)
  return replaced(list, { projectId: 'agenda', runs: [], ...known, ...plan })
}
