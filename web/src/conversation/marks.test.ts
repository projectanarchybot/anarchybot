import { describe, expect, it } from 'vitest'
import { around, moved } from './marks'

describe('points on a picture', () => {
  it('keeps a point moved by the arrows on the picture', () => {
    expect(moved({ x: 99, y: 0, said: '' }, 5, -5)).toEqual({ x: 100, y: 0, said: '' })
  })

  it('cuts around a point at a corner without leaving the picture', () => {
    expect(around({ x: 100, y: 0, said: '' }, 1000, 500)).toEqual({ x: 850, y: 0, width: 150, height: 150 })
  })
})
