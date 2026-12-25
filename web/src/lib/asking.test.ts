import { beforeAll, expect, test } from 'vitest'
import { Asking } from './asking.svelte'
import { speakPages } from './page-texts'

beforeAll(speakPages)

/** Work that goes on until it is told to end, and what was begun so far. */
function works() {
  const begun: string[] = []
  const ends = new Map<string, (failed?: Error) => void>()
  const work = (name: string) => () =>
    new Promise<void>((done, fail) => {
      begun.push(name)
      ends.set(name, (failed) => (failed ? fail(failed) : done()))
    })
  return { begun, work, end: (name: string, failed?: Error) => ends.get(name)!(failed) }
}

test('what is asked in turn waits for the one on its way, and the same again is not done twice', async () => {
  const asking = new Asking()
  const { begun, work, end } = works()
  const first = asking.run(work('first'))
  const second = asking.inTurn('second', work('second'))
  const third = asking.inTurn('third', work('third'))
  expect(await asking.inTurn('third', work('again'))).toBe(false)
  expect(await asking.run(work('dropped'))).toBe(false)
  expect(begun).toEqual(['first'])

  end('first')
  expect(await first).toBe(true)
  await expect.poll(() => begun).toEqual(['first', 'second'])
  end('second', new Error('refused'))
  expect(await second).toBe(false)
  await expect.poll(() => begun).toEqual(['first', 'second', 'third'])
  end('third')
  expect(await third).toBe(true)
  // Why one did not work is still said when the next one did.
  expect(asking.failure).toBeDefined()
  expect(asking.busy).toBe(false)

  // Once done, the same may be asked again.
  const once = asking.inTurn('third', work('once more'))
  await expect.poll(() => begun.at(-1)).toBe('once more')
  end('once more')
  expect(await once).toBe(true)
})
