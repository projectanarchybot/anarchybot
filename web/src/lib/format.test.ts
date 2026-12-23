import { describe, expect, it } from 'vitest'
import { duration, since, stopwatch } from './format'
import { fileSize, minutesSince, minutesUntil } from './page-format'
import { t } from './texts'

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

describe('since', () => {
  const now = new Date(2026, 11, 22, 15, 0).getTime()

  it('says the time today, then yesterday, then the date', () => {
    expect(since(new Date(2026, 11, 22, 9, 5).getTime(), now)).toBe('9:05')
    expect(since(new Date(2026, 11, 21, 23, 59).getTime(), now)).toBe(t.yesterday)
    expect(since(new Date(2026, 11, 18, 12, 0).getTime(), now)).toMatch(/18/)
  })
})

describe('minutes', () => {
  it.each([
    [720_000, 12],
    [60_001, 2],
    [1, 1],
    [-5, 0],
  ])('%i ms ahead are %i left', (ahead, minutes) => expect(minutesUntil(1_000_000 + ahead, 1_000_000)).toBe(minutes))

  it.each([
    [0, 1],
    [185_000, 3],
  ])('%i ms ago are %i passed', (ago, minutes) => expect(minutesSince(1_000_000 - ago, 1_000_000)).toBe(minutes))
})
