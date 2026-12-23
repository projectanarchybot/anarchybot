import { describe, expect, it } from 'vitest'
import { beside, planMove, reorder, startOfWeek, withBot } from './board'

const column = [{ id: 'a' }, { id: 'b' }, { id: 'c' }]

describe('letting a card go', () => {
  it('gives it to the bot when it is let go in doing', () => {
    expect(planMove({ id: 'a', stage: 'todo' }, 'doing')).toEqual({ kind: 'start' })
  })

  it('does not give a task that repeats', () => {
    const repeat = { every: 'week', interval: 1 } as never
    expect(planMove({ id: 'a', stage: 'todo', repeat }, 'doing')).toEqual({ kind: 'repeats' })
  })

  it('leaves to the bot who waits and who already has it', () => {
    expect(planMove({ id: 'a', stage: 'todo' }, 'waiting')).toEqual({ kind: 'none' })
    expect(planMove({ id: 'a', stage: 'waiting' }, 'doing')).toEqual({ kind: 'none' })
    expect(planMove({ id: 'a', stage: 'doing' }, 'todo')).toEqual({ kind: 'move', stage: 'todo' })
  })

  it('changes its place in the same column', () => {
    expect(planMove({ id: 'a', stage: 'todo' }, 'todo', 'c')).toEqual({ kind: 'move', stage: 'todo', before: 'c' })
    expect(planMove({ id: 'a', stage: 'todo' }, 'todo', 'a')).toEqual({ kind: 'none' })
  })
})

describe('the keyboard', () => {
  it('goes through the columns a person moves cards to', () => {
    expect(beside({ stage: 'todo' }, 1)).toBe('doing')
    expect(beside({ stage: 'waiting' }, -1)).toBe('todo')
    expect(beside({ stage: 'done' }, 1)).toBeUndefined()
  })

  it('moves one place, and nowhere past the ends', () => {
    expect(reorder(column, 'b', -1)).toEqual({ before: 'a' })
    expect(reorder(column, 'b', 1)).toEqual({ before: undefined })
    expect(reorder(column, 'a', -1)).toBeUndefined()
    expect(reorder(column, 'c', 1)).toBeUndefined()
  })
})

it('knows the cards a bot is on', () => {
  expect(withBot({ stage: 'waiting' })).toBe(true)
  expect(withBot({ stage: 'done' })).toBe(false)
})

it('begins the week on a Monday', () => {
  expect(startOfWeek(new Date(2026, 11, 27, 15).getTime())).toBe(new Date(2026, 11, 21).getTime())
})
