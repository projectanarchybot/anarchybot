import { expect, test } from 'vitest'
import { Newest } from './newest'

/** A question whose answer comes when the test says so. */
function later() {
  let answer!: (value: string) => void
  const asked = new Promise<string>((resolve) => (answer = resolve))
  return { asked, answer }
}

test('what was read before a change does not come after it', async () => {
  const newest = new Newest()
  const read = later()
  const change = later()
  const reading = newest.answer(read.asked, true)
  const changing = newest.answer(change.asked, false)
  change.answer('new')
  expect(await changing).toBe('new')
  read.answer('old')
  expect(await reading).toBeUndefined()
})

test('a read sent while a change is on its way is not kept after it either', async () => {
  const newest = new Newest()
  const change = later()
  const read = later()
  const changing = newest.answer(change.asked, false)
  const reading = newest.answer(read.asked, true)
  change.answer('new')
  await changing
  read.answer('old')
  expect(await reading).toBeUndefined()
})

test('a read that no change crossed is kept', async () => {
  const newest = new Newest()
  await newest.answer(Promise.resolve('new'), false)
  expect(await newest.answer(Promise.resolve('read'), true)).toBe('read')
})
