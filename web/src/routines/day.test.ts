import { expect, test } from 'vitest'
import type { Routine, When } from '../lib/protocol'
import { arrange, SLOT, today } from './day'

/** Tuesday, the 22nd of December, at 9:41. */
const NOW = new Date(2026, 11, 22, 9, 41).getTime()

const routine = (id: string, when: When, more: Partial<Routine> = {}): Routine => ({
  id,
  name: id,
  agentId: 'nina',
  task: id,
  on: true,
  when,
  zone: 'America/Sao_Paulo',
  where: 'same',
  projectId: 'casa',
  runs: [],
  ...more,
})
const clock = (at: string, days = [1, 2, 3, 4, 5, 6, 7]): When => ({ kind: 'clock', days, at })

test('only what is on and has an hour today is on the line, the earliest first', () => {
  const list = [
    routine('noite', clock('21:00')),
    routine('segunda', clock('09:00', [1])),
    routine('parada', clock('10:00'), { on: false }),
    routine('intervalo', { kind: 'every', minutes: 60 }),
    routine('mes', { kind: 'clock', days: [], at: '08:00', monthDay: 22 }),
  ]
  expect(today(list, NOW).map((one) => one.id)).toEqual(['mes', 'noite'])
})

test('sides alternate from now, and nothing lies over its neighbour', () => {
  const list = ['07:30', '08:40', '12:00', '17:00', '21:00'].map((at) => routine(at, clock(at)))
  const { placed } = arrange(today(list, NOW), 9 * 60 + 41, 1228)
  expect(placed.map((one) => one.above)).toEqual([false, true, true, false, true])

  const crowded = arrange(today([routine('a', clock('09:00')), routine('b', clock('09:00')), routine('c', clock('09:00'))], NOW), 600, 700)
  for (const above of [true, false]) {
    const row = crowded.placed.filter((one) => one.above === above).map((one) => one.x)
    for (const [index, x] of row.slice(1).entries()) expect(x - row[index]!).toBeGreaterThanOrEqual(SLOT)
  }
})
