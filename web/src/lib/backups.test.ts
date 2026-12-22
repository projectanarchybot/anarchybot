import { describe, expect, it } from 'vitest'
import { daysWithCopy, streak } from './backups'

const now = new Date(2026, 11, 22, 15, 0).getTime()
const daysAgo = (days: number): number => new Date(2026, 11, 22 - days, 3, 0).getTime()

describe('the last 14 days', () => {
  it('marks the days that have a copy, oldest first', () => {
    const days = daysWithCopy([daysAgo(0), daysAgo(13), daysAgo(20)], now)
    expect(days).toHaveLength(14)
    expect(days.flatMap((had, index) => (had ? [index] : []))).toEqual([0, 13])
  })

  it.each([
    [[0, 1, 2], 3],
    [[1, 2], 2],
    [[2, 3], 0],
    [[], 0],
  ])('copies %j days ago make %i in a row', (ago, days) => expect(streak(daysWithCopy(ago.map(daysAgo), now))).toBe(days))
})
