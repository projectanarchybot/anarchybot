import { describe, expect, it } from 'vitest'
import { hourRange, proposalOf, sideBySide, weekDays, mondayOf } from './week'

const at = (hour: number, minute = 0) => new Date(2026, 11, 22, hour, minute).getTime()
const span = (from: number, to: number) => ({ startAt: at(from), endAt: at(to) })

describe('the week', () => {
  it('begins on Monday and holds seven days', () => {
    const days = weekDays(mondayOf(at(15)))

    expect(days.map((day) => new Date(day).getDate())).toEqual([21, 22, 23, 24, 25, 26, 27])
    expect(new Date(mondayOf(at(15), 1)).getDate()).toBe(28)
  })

  it('puts what overlaps side by side and the rest alone', () => {
    const placed = sideBySide([span(9, 11), span(10, 12), span(11, 12), span(14, 15)])

    expect(placed.map((one) => [one.lane, one.lanes])).toEqual([
      [0, 2],
      [1, 2],
      [0, 2],
      [0, 1],
    ])
  })

  it('reaches further only when something is earlier or later', () => {
    expect(hourRange([span(9, 10)])).toEqual([8, 20])
    expect(hourRange([span(6, 7), span(22, 23)])).toEqual([6, 23])
  })

  it('reads what a bot asks to put in the calendar', () => {
    const asked = proposalOf('Add to: Pessoal\nRevisão do carro\n2026-12-22 15:00 to 2026-12-22 16:00')

    expect(asked).toEqual({ kind: 'add', title: 'Revisão do carro', startAt: at(15), endAt: at(16), allDay: false })
    expect(proposalOf('Remove every time from: Casa\nIoga\n2026-12-22 to 2026-12-22')?.kind).toBe('remove')
    expect(proposalOf('Sends one request')).toBeUndefined()
  })
})
