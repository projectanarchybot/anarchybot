import { expect, test } from 'vitest'
import type { AccountLimit, LimitWindow } from '../lib/protocol'
import { leftOf, linesOf, nextOf, ringsOf, timeLeft, toneOf } from './limits'

const HOUR = 60 * 60_000
const window = (more: Partial<LimitWindow> = {}): LimitWindow => ({ minutes: 300, seenAt: 0, ...more })
const account = (more: Partial<AccountLimit> = {}): AccountLimit =>
  ({ id: 'a', engine: 'claude', name: '', inUse: true, state: 'fine', windows: [], ...more }) as AccountLimit

test('what was not told is unknown, and never nothing nor all', () => {
  expect(leftOf(window())).toBeUndefined()
  expect(leftOf(window({ usedPercent: 75 }))).toBe(25)
  expect(leftOf(window({ usedPercent: 120 }))).toBe(0)
  expect(timeLeft(window(), 0)).toBeUndefined()
  expect(timeLeft(window({ resetsAt: 2.5 * HOUR }), 0)).toBe(0.5)
  expect(timeLeft(window({ resetsAt: 2.5 * HOUR, minutes: undefined }), 0)).toBeUndefined()
})

test('a window is orange only when it would end before it renews, and red when used up', () => {
  expect(toneOf(window({ usedPercent: 90 }))).toBe('green')
  expect(toneOf(window({ usedPercent: 75, runsOutAt: HOUR }))).toBe('orange')
  expect(toneOf(window({ usedPercent: 100, runsOutAt: HOUR }))).toBe('red')
})

test('a ring shows the least left of the account in use of each engine', () => {
  const windows = [window({ usedPercent: 20 }), window({ usedPercent: 75, runsOutAt: HOUR }), window({ name: 'Fable', usedPercent: 99 })]
  expect(ringsOf([account({ windows })])).toEqual([{ engine: 'claude', left: 25, tone: 'orange', account: expect.anything() }])
  expect(ringsOf([account({ state: 'limited' })])).toEqual([{ engine: 'claude', left: 0, tone: 'red', account: expect.anything() }])
  expect(ringsOf([account({ windows: [window()] }), account({ windows, inUse: false }), account({ engine: undefined })])).toEqual([])
})

test('the others wait their turn in their order, and those at a limit rest', () => {
  const lines = linesOf([
    account({ id: 'now' }),
    account({ id: 'out', inUse: false, state: 'signedOut' }),
    account({ id: 'full', inUse: false, state: 'limited' }),
    account({ id: 'next', inUse: false }),
    account({ id: 'service', engine: undefined }),
  ])
  expect(Object.values(lines).map((list: AccountLimit[]) => list.map((one) => one.id))).toEqual([['now'], ['out', 'next'], ['full'], ['service']])
})

test('the next that may take over can answer and is of the same tool', () => {
  const waiting = (more: Partial<AccountLimit>) => account({ inUse: false, ...more })
  const all = [waiting({ id: 'other', engine: 'codex' }), waiting({ id: 'out', state: 'signedOut' }), waiting({ id: 'came', included: true }), waiting({ id: 'next' })]
  expect(nextOf(all, 'claude')?.id).toBe('next')
  expect(nextOf(all.slice(0, 3), 'claude')).toBeUndefined()
})
