import { describe, expect, test } from 'vitest'
import { forecast, monthBack, monthKey } from './month'

describe('months', () => {
  test('go back over the turn of the year', () => {
    const january = new Date(2027, 0, 31).getTime()
    expect(monthKey(monthBack(january, 0))).toBe('2027-01')
    expect(monthKey(monthBack(january, 2))).toBe('2026-11')
  })

  test('are forecast only after their first three days', () => {
    expect(forecast(3, 3, 31)).toBeUndefined()
    expect(forecast(18.4, 22, 31)).toBe(26)
  })
})
