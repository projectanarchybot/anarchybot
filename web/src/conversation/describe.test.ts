import { expect, test } from 'vitest'
import type { Activity, Agent } from '../lib/protocol'
import { describe } from './describe'

const nina = (): Agent => ({ id: 'n', name: 'Nina', role: '', engine: 'claude', model: 'a', shape: 'arch', color: 'orange' })
const title = (activity: Activity) => describe(activity, nina).title
const limit = { agentId: 'n', state: 'limit', usedUsd: 3, limitUsd: 3 } as const

test('a bot stopped by the limit of the day says so, its own or of all', () => {
  expect(title({ ...limit, of: 'agent', day: true })).toBe('Nina hit the daily limit')
  expect(title({ ...limit, of: 'all', day: true })).toBe('Nina stopped at the daily limit of everyone')
  expect(title({ ...limit, of: 'agent' })).toBe('Nina hit the monthly limit')
})

test('a pause for the part kept for the person is told apart from a limit', () => {
  const paused = { agentId: 'n', state: 'paused', until: 0 } as const
  expect(title({ ...paused, kept: true })).toBe('Nina is waiting: the rest is reserved for you')
  expect(title(paused)).toBe('Nina is waiting for the limit')
})
