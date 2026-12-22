import { describe, expect, it } from 'vitest'
import { duration, fileSize, stopwatch } from './format'

describe('stopwatch', () => {
  it.each([
    [0, '0:00'],
    [46_900, '0:46'],
    [725_000, '12:05'],
    [3_723_000, '1:02:03'],
    [-50, '0:00'],
  ])('%i ms is %s', (ms, shown) => expect(stopwatch(ms)).toBe(shown))
})

describe('duration', () => {
  it.each([
    [12_000, '12 s'],
    [59_600, '1 min'],
    [134_000, '2 min 14 s'],
  ])('%i ms is %s', (ms, shown) => expect(duration(ms)).toBe(shown))

  it('keeps one decimal under ten seconds', () => expect(duration(840)).toMatch(/^0[.,]8 s$/))
})

describe('fileSize', () => {
  it('picks the unit', () => {
    expect(fileSize(900)).toBe('900 B')
    expect(fileSize(240_000)).toBe('240 KB')
    expect(fileSize(1_200_000)).toMatch(/^1[.,]2 MB$/)
  })
})
