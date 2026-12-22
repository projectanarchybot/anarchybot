import { afterEach, describe, expect, it, vi } from 'vitest'
import { codeDigits, enter } from './session'

afterEach(() => vi.unstubAllGlobals())

describe('the code', () => {
  it.each([
    ['482 913', '482913'],
    ['48-29-13', '482913'],
    ['abc4', '4'],
    ['48291377', '482913'],
  ])('%s is read as %s', (typed, digits) => expect(codeDigits(typed)).toBe(digits))
})

const answering = (status: number, headers: Record<string, string> = {}) =>
  vi.stubGlobal('fetch', async () => new Response(null, { status, headers }))

describe('entering', () => {
  it.each([
    [204, 'in'],
    [401, 'wrong'],
    [500, 'unreachable'],
  ])('%i is %s', async (status, is) => {
    answering(status)
    await expect(enter('000000')).resolves.toEqual({ is })
  })

  it('says until when to wait after too many tries', async () => {
    vi.spyOn(Date, 'now').mockReturnValue(1000)
    answering(429, { 'Retry-After': '30' })
    await expect(enter('000000')).resolves.toEqual({ is: 'locked', until: 31_000 })
  })

  it('says when the program cannot be reached', async () => {
    vi.stubGlobal('fetch', async () => {
      throw new TypeError('offline')
    })
    await expect(enter('000000')).resolves.toEqual({ is: 'unreachable' })
  })
})
