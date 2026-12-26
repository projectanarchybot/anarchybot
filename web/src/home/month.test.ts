import { describe, expect, it } from 'vitest'
import { enough, monthShown } from './month'

const at = (year: number, month: number, day: number) => new Date(year, month - 1, day, 15).getTime()
const span = (year: number, month: number) => ({ from: new Date(year, month - 1, 1).getTime(), to: new Date(year, month, 1).getTime() })

describe('the month looked back at', () => {
  // Catches a card that stays all month, or that is of the month that just began.
  it('shows on its last day and on the two after', () => {
    expect(monthShown(at(2026, 12, 31))).toEqual(span(2026, 12))
    expect(monthShown(at(2027, 1, 1))).toEqual(span(2026, 12))
    expect(monthShown(at(2027, 1, 2))).toEqual(span(2026, 12))
    expect(monthShown(at(2027, 2, 28))).toEqual(span(2027, 2))
    expect(monthShown(at(2028, 2, 28))).toBeUndefined()
    expect(monthShown(at(2027, 1, 3))).toBeUndefined()
    expect(monthShown(at(2026, 12, 30))).toBeUndefined()
  })

  it('is left out when too little happened', () => {
    const month = { bots: 1, answers: 9, tasks: 40, routines: 40, noted: 40 }
    expect(enough(month)).toBe(false)
    expect(enough({ ...month, answers: 10 })).toBe(true)
  })
})
