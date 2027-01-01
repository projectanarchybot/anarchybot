import { describe, expect, it } from 'vitest'
import { MOST_ZOOM, moved, onto, pinched, placed, pointed, walked, WHOLE } from './gestures'

const room = { width: 400, height: 600 }
const page = { width: 800, height: 600 }

describe('the fingers on the picture', () => {
  it('shows the whole page in the middle of the room', () => {
    expect(placed(WHOLE, room, page)).toEqual({ scale: 0.5, left: 0, top: 150 })
  })

  it('keeps what was between two fingers between them', () => {
    const before: [{ x: number; y: number }, { x: number; y: number }] = [{ x: 150, y: 300 }, { x: 250, y: 300 }]
    const zoom = pinched(WHOLE, before, [{ x: 100, y: 300 }, { x: 300, y: 300 }], room, page)
    expect(zoom).toEqual({ by: 2, x: 0, y: 0 })
  })

  it('does not enlarge past its limit nor shrink below the whole page', () => {
    const narrow: [{ x: number; y: number }, { x: number; y: number }] = [{ x: 199, y: 300 }, { x: 201, y: 300 }]
    const wide: [{ x: number; y: number }, { x: number; y: number }] = [{ x: 0, y: 300 }, { x: 400, y: 300 }]
    expect(pinched(WHOLE, narrow, wide, room, page).by).toBe(MOST_ZOOM)
    expect(pinched(WHOLE, wide, narrow, room, page)).toEqual(WHOLE)
  })

  it('never walks past the edge', () => {
    expect(walked({ by: 2, x: 0, y: 0 }, 1000, 1000, room, page)).toEqual({ by: 2, x: 200, y: 0 })
  })

  it('moves the pointer by what the finger went, inside the page', () => {
    expect(pointed({ x: 100, y: 100 }, 10, -500, 0.5, page)).toEqual({ x: 120, y: 0 })
  })

  it('tells a finger that stayed from one that went', () => {
    expect(moved({ x: 0, y: 0 }, { x: 5, y: 5 })).toBe(false)
    expect(moved({ x: 0, y: 0 }, { x: 9, y: 0 })).toBe(true)
  })

  it('enlarges a small box until a finger can press it, in the middle of the room', () => {
    const phone = { width: 400, height: 600 }
    const zoom = onto({ x: 190, y: 290, width: 20, height: 20, framed: false }, phone, phone)
    expect(zoom).toEqual({ by: 2.2, x: 0, y: 0 })
    const spot = placed(onto({ x: 40, y: 300, width: 22, height: 22, framed: false }, phone, phone), phone, phone)
    expect(spot.left + 51 * spot.scale).toBeGreaterThanOrEqual(0)
    expect(22 * spot.scale).toBe(44)
  })

  it('leaves whole a box that is large enough, and fills the room with a frame', () => {
    const phone = { width: 400, height: 600 }
    expect(onto({ x: 10, y: 10, width: 60, height: 60, framed: false }, phone, phone)).toEqual(WHOLE)
    expect(onto({ x: 50, y: 268, width: 300, height: 64, framed: true }, phone, phone).by).toBeCloseTo(4 / 3)
  })
})
