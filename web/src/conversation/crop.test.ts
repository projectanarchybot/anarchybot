import { describe, expect, it } from 'vitest'
import { cut, dragged, inside } from './crop'

describe('a piece of the screen', () => {
  it('is cut at the size of the picture, of two screens side by side', () => {
    const shown = { width: 372, height: 105 }
    const picture = { width: 3840, height: 1080 }
    expect(cut({ x: 186, y: 0, width: 186, height: 105 }, shown, picture)).toEqual({ x: 1920, y: 0, width: 1920, height: 1080 })
  })

  it('is the same piece however much the page is zoomed', () => {
    const picture = { width: 1280, height: 720 }
    const near = cut({ x: 32, y: 18, width: 160, height: 90 }, { width: 320, height: 180 }, picture)
    const zoomed = cut({ x: 48, y: 27, width: 240, height: 135 }, { width: 480, height: 270 }, picture)
    expect(zoomed).toEqual(near)
  })

  it('goes from corner to corner whichever way it was dragged', () => {
    expect(dragged({ x: 90, y: 80 }, { x: 10, y: 20 })).toEqual({ x: 10, y: 20, width: 80, height: 60 })
  })

  it('never leaves the picture, nor is empty', () => {
    expect(inside({ x: -5, y: 95, width: 0, height: 20 }, { width: 100, height: 100 })).toEqual({ x: 0, y: 80, width: 1, height: 20 })
  })
})
