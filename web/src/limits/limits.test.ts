import { expect, test } from 'vitest'
import type { AccountLimit, LimitWindow } from '../lib/protocol'
import { leftOf, ringsOf, timeLeft, toneOf } from './limits'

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
  expect(ringsOf([account({ windows })])).toEqual([{ engine: 'claude', left: 25, tone: 'orange' }])
  expect(ringsOf([account({ state: 'limited' })])).toEqual([{ engine: 'claude', left: 0, tone: 'red' }])
  expect(ringsOf([account({ windows: [window()] }), account({ windows, inUse: false }), account({ engine: undefined })])).toEqual([])
})
