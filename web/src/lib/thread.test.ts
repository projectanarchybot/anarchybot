import { describe, expect, it } from 'vitest'
import { grouped, thread } from './thread'

const call = { id: 'c', agentId: 'a', startedAt: 10, endedAt: 20 }
const messages = [{ at: 5 }, { at: 12 }, { at: 18 }, { at: 30 }]
const shown = (open: string[], hasOlder = false, of = messages) =>
  thread(of, [call], new Set(open), hasOlder).map((row) => row.card?.id ?? row.message?.at)

describe('the calls of a conversation', () => {
  it('folds what was said under the card of the call', () => {
    expect(shown([])).toEqual([5, 'c', 30])
    expect(shown(['c'])).toEqual([5, 'c', 12, 18, 30])
  })

  it('stands at the end when nothing came after, and waits for what is older', () => {
    expect(shown([], false, [{ at: 5 }])).toEqual([5, 'c'])
    expect(shown([], true, [{ at: 30 }])).toEqual([30])
  })
})

describe('the groups of a thread', () => {
  const groups = (rows: (number | string)[]) => grouped(rows, (row) => (typeof row === 'number' ? row : undefined)).map((group) => group.rows)

  it('puts what says no group with what comes after it', () => {
    expect(groups(['c', 0, 0, 'd', 1, 'e'])).toEqual([['c', 0, 0], ['d', 1, 'e']])
    expect(groups(['c'])).toEqual([['c']])
    expect(groups([])).toEqual([])
  })
})
