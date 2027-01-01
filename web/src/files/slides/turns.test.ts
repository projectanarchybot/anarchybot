import { describe, expect, it } from 'vitest'
import { turned } from './turns'

describe('the keys of a presentation', () => {
  it('turns the pages, and stays at the ends', () => {
    expect(turned('ArrowRight', 0, 3)).toBe(1)
    expect(turned(' ', 2, 3)).toBe(2)
    expect(turned('PageUp', 0, 3)).toBe(0)
    expect(turned('End', 0, 3)).toBe(2)
    expect(turned('Home', 2, 3)).toBe(0)
  })

  it('leaves the other keys alone', () => {
    expect(turned('Tab', 1, 3)).toBeUndefined()
  })
})
