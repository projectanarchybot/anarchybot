import { expect, test } from 'vitest'
import type { Activity, Agent, Request } from './protocol'
import { botState, JUST_DONE_MS } from './state'

const agent: Agent = { id: 'n', name: 'Nina', role: '', engine: 'claude', model: 'a', shape: 'arch', color: 'orange' }
const NOW = 1_000_000_000
const request = { agentId: 'n' } as Request
const working = (more: Partial<Activity> = {}) => ({ conversationId: 'c', activity: { agentId: 'n', state: 'working', since: 1, ...more } as Activity })

type Case = Partial<{ requests: Request[]; live: ReturnType<typeof working>[]; freeSince: number; listening: boolean; seenAt: number }>
const of = ({ requests = [], live = [], freeSince, listening = false, seenAt = NOW }: Case) =>
  botState({ requests, live, agents: [{ ...agent, freeSince }] }, 'n', { listening, seenAt, now: NOW })

test('each state by what there is to say of the bot', () => {
  expect(of({})).toBe('resting')
  expect(of({ listening: true })).toBe('listening')
  expect(of({ live: [working()] })).toBe('thinking')
  expect(of({ live: [working({ step: { kind: 'read', target: 'a' } } as Partial<Activity>)] })).toBe('working')
  expect(of({ live: [working({ writing: true } as Partial<Activity>)] })).toBe('working')
  expect(of({ requests: [request] })).toBe('waiting')
})

test('it says it is done for a while, and until seen', () => {
  expect(of({ freeSince: NOW - 1 })).toBe('done')
  expect(of({ freeSince: NOW - JUST_DONE_MS })).toBe('resting')
  expect(of({ freeSince: NOW - JUST_DONE_MS, seenAt: NOW - JUST_DONE_MS - 1 })).toBe('done')
})

test('what matters most is said first', () => {
  const all = { requests: [request], live: [working()], freeSince: NOW, listening: true }
  expect(of(all)).toBe('waiting')
  expect(of({ ...all, requests: [] })).toBe('thinking')
  expect(of({ ...all, requests: [], live: [] })).toBe('done')
})
