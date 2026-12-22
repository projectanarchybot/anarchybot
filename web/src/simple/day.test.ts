import { describe, expect, it } from 'vitest'
import type { ConversationSummary, Routine, Run } from '../lib/protocol'
import { today } from './day'

const at = (hour: number, day = 22) => new Date(2026, 11, day, hour).getTime()
const run = (hour: number, status: Run['status'], day = 22): Run => ({ at: at(hour, day), status, conversationId: 'r', messageId: 'm' })
const conversation = (id: string, hour: number, waiting = 0): ConversationSummary => ({
  id,
  title: id,
  agentIds: [],
  latest: '',
  waiting,
  updatedAt: at(hour),
})
const routine: Routine = {
  id: 'summary',
  name: 'Resumo da manhã',
  agentId: 'lia',
  task: 'Conte o dia',
  on: true,
  when: { kind: 'clock', days: [1], at: '18:00' },
  zone: 'America/Sao_Paulo',
  where: 'same',
  projectId: 'p',
  next: at(18),
  runs: [run(8, 'done'), run(8, 'done', 21), run(9, 'running')],
}

describe('the day', () => {
  it('puts what ended and what is to come in the order of the clock', () => {
    const talks = [conversation('tarde', 11), conversation('r', 8), conversation('busy', 10), conversation('asks', 10, 1)]
    const { ended, coming } = today([routine], talks, new Set(['busy']), at(12))

    expect(ended.map((entry) => entry.title)).toEqual(['Resumo da manhã', 'tarde'])
    expect(coming.map((entry) => entry.at)).toEqual([at(18)])
  })

  it('promises nothing of a routine that is off', () => {
    const { coming } = today([{ ...routine, on: false }], [], new Set(), at(12))

    expect(coming).toEqual([])
  })
})
