import { describe, expect, it } from 'vitest'
import { byWeekday, lastWeeks, shares, squares } from './year'

describe('the year of the profile', () => {
  // Catches the requests of a day counted on another day of the week: 2027 begins on a Friday.
  it('sums by the day of the week', () => {
    expect(byWeekday(2027, [2, 0, 1, 0, 0, 0, 0, 3])).toEqual([1, 0, 0, 0, 0, 5, 0])
  })

  // Catches a day without requests drawn as used, and the most used not standing out.
  it('draws each day once, by how much it was used', () => {
    const { paths, width } = squares(2027, [0, 1, 3])
    expect(paths.map((path) => path.split('M').length - 1)).toEqual([1, 1, 0, 1])
    expect(width).toBe(23)
  })

  // Catches a phone showing the beginning of the year, and not the weeks that lead to today.
  it('cuts the drawing to the last weeks', () => {
    expect(lastWeeks(2027, 0, 30)).toEqual({ x: 0, width: 387 })
    expect(lastWeeks(2027, 364, 30)).toEqual({ x: 299, width: 387 })
  })

  // Catches shares of nothing where an engine tells no cost.
  it('shares by cost, and by requests where there is no cost', () => {
    const bot = (requests: number, spentUsd: number) => ({ requests, spentUsd })
    expect(shares([bot(1, 3), bot(9, 1)]).map((one) => one.share)).toEqual([75, 25])
    expect(shares([bot(1, 0), bot(3, 0)]).map((one) => one.share)).toEqual([75, 25])
  })
})
