import { expect, test } from 'vitest'
import { HEARD_RATE, WAV_HEADER } from '../voice/sound'
import { ANSWER_MS, Cutter, LIMIT_MS, SILENCE_MS, watch } from './pieces'

/** 50 ms of what is heard, as the microphone gives it. */
const chunk = new Int16Array(HEARD_RATE / 20).fill(1000)
const seconds = (piece: Blob) => (piece.size - WAV_HEADER) / 2 / HEARD_RATE

test('cuts at the first quiet after a while, and at the latest after half a minute', () => {
  const cutter = new Cutter()
  const cut = (chunks: number, level: number) => Array.from({ length: chunks }, () => cutter.take(chunk, level)).filter((piece) => piece !== undefined)
  expect(cut(20 * 20, 0)).toEqual([])
  expect(cut(9 * 20, 1)).toEqual([])
  expect(seconds(cut(1, 0)[0]!)).toBeCloseTo(29.05)
  expect(cut(30 * 20, 1).map(seconds)).toEqual([30])
  expect(cutter.rest()).toBeUndefined()
})

test('two hours of speech come in pieces that add up to two hours', () => {
  const cutter = new Cutter()
  let total = 0
  let longest = 0
  for (let at = 0; at < 2 * 60 * 60 * 20; at++) {
    const piece = cutter.take(chunk, at % 7 === 0 ? 0 : 1)
    if (!piece) continue
    total += seconds(piece)
    longest = Math.max(longest, seconds(piece))
  }
  const rest = cutter.rest()
  expect(total + (rest ? seconds(rest) : 0)).toBeCloseTo(7200)
  expect(longest).toBeLessThanOrEqual(30)
})

test('asks after a long silence, pauses without an answer and stops at the limit', () => {
  expect(watch(60_000, 0)).toBe('listen')
  expect(watch(SILENCE_MS, SILENCE_MS)).toBe('ask')
  expect(watch(SILENCE_MS + ANSWER_MS, SILENCE_MS + ANSWER_MS)).toBe('silent')
  expect(watch(LIMIT_MS, 0)).toBe('limit')
})
