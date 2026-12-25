import { describe, expect, it } from 'vitest'
import { dragged, held, sideOf, whole } from './crop'

const wide = { width: 400, height: 200 }

describe('the square of a photo', () => {
  it('starts in the middle, as big as the short side', () => {
    expect(whole(wide)).toEqual({ x: 200, y: 100, zoom: 1 })
    expect(sideOf(wide, 1)).toBe(200)
  })

  it('goes against the drag, and never past the edge', () => {
    expect(dragged(wide, whole(wide), 0.25, 0.25)).toEqual({ x: 150, y: 100, zoom: 1 })
    expect(dragged(wide, whole(wide), -9, 0).x).toBe(300)
  })

  it('is held to what can be brought near, and inside again when brought back', () => {
    expect(held(wide, { x: 50, y: 50, zoom: 9 })).toEqual({ x: 50, y: 50, zoom: 4 })
    expect(held(wide, { x: 390, y: 10, zoom: 0.2 })).toEqual({ x: 300, y: 100, zoom: 1 })
  })
})
