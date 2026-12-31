import { describe, expect, it } from 'vitest'
import type { BoardPiece } from '../../lib/protocol'
import { changed, extent, merged, nextTo, noteAt, recognized, undoOf, type Point } from './model'

const note = (id: string, x: number, y: number): BoardPiece => ({ id, kind: 'note', x, y, w: 116, h: 84, tone: 'amber', text: id })

/** A walk through these corners, a step at a time, as a finger makes it. */
const walked = (...corners: Point[]): Point[] =>
  corners.slice(1).flatMap((to, index) => {
    const from = corners[index]!
    return Array.from({ length: 11 }, (_, step) => ({ x: from.x + ((to.x - from.x) * step) / 10, y: from.y + ((to.y - from.y) * step) / 10 }))
  })

describe('what a stroke of the hand becomes', () => {
  it('straightens a stroke that goes one way into a line', () => {
    const made = recognized(walked({ x: 10, y: 10 }, { x: 110, y: 13 }))
    expect(made).toMatchObject({ kind: 'line', x: 10, y: 10, points: [0, 0, 100, 3] })
  })

  it('makes a box of a stroke that goes round the four corners', () => {
    const made = recognized(walked({ x: 0, y: 0 }, { x: 100, y: 2 }, { x: 98, y: 60 }, { x: 2, y: 61 }, { x: 1, y: 3 }))
    expect(made).toMatchObject({ kind: 'box', x: 0, y: 0, w: 100, h: 61 })
  })

  it('leaves a circle as it was drawn', () => {
    const round = Array.from({ length: 60 }, (_, step) => ({ x: 50 + 50 * Math.cos((step / 59) * 2 * Math.PI), y: 50 + 50 * Math.sin((step / 59) * 2 * Math.PI) }))
    expect(recognized(round).kind).toBe('draw')
  })
})

describe('what is on the board', () => {
  it('joins the changes of others without moving what is being held', () => {
    const mine = [note('a', 0, 0), note('b', 0, 0)]
    const theirs = merged(mine, { full: false, pieces: [note('a', 9, 0), note('c', 1, 1)], removed: ['b'] }, new Set(['a']))
    expect(theirs.map((piece) => [piece.id, piece.x])).toEqual([
      ['a', 0],
      ['c', 1],
    ])
  })

  it('takes a whole board in the place of what there was, but what is being held', () => {
    const now = merged([note('a', 5, 0), note('gone', 0, 0)], { full: true, pieces: [note('a', 9, 0)], removed: [] }, new Set(['a']))
    expect(now.map((piece) => [piece.id, piece.x])).toEqual([['a', 5]])
  })

  it('takes a change back, what it made and what it removed', () => {
    const before = [note('a', 0, 0), note('b', 0, 0)]
    const change = { put: [note('a', 9, 0), note('c', 1, 1)], removed: ['b'] }
    const after = changed(before, change)
    const back = changed(after, undoOf(before, change))
    expect(new Map(back.map((piece) => [piece.id, piece.x]))).toEqual(new Map([['a', 0], ['b', 0]]))
  })

  it('finds the piece that way, the nearest first', () => {
    const pieces = [note('here', 0, 0), note('near', 150, 10), note('far', 400, 0), note('below', 0, 200)]
    expect(nextTo(pieces, pieces[0]!, 'ArrowRight')?.id).toBe('near')
    expect(nextTo(pieces, pieces[0]!, 'ArrowDown')?.id).toBe('below')
    expect(nextTo(pieces, pieces[0]!, 'ArrowLeft')).toBeUndefined()
  })

  it('puts a new note where no other starts', () => {
    const first = noteAt([], { x: 100, y: 100 })
    const second = noteAt([note('a', first.x, first.y)], { x: 100, y: 100 })
    expect(second).not.toEqual(first)
  })

  it('knows the room a line takes, which has no size of its own', () => {
    const line: BoardPiece = { id: 'l', kind: 'line', x: 10, y: 10, tone: 'plain', points: [0, 0, -5, 20] }
    expect(extent(line)).toEqual({ left: 5, top: 10, width: 5, height: 20 })
  })
})
