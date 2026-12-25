import { afterEach, beforeEach, expect, test, vi } from 'vitest'

/** A part whose arrival the test decides. */
function held() {
  let come = () => {}
  let fail = () => {}
  const load = vi.fn(
    () =>
      new Promise<void>((resolve, reject) => {
        come = resolve
        fail = () => reject(new Error('the network fell'))
      }),
  )
  return { load, come: () => come(), fail: () => fail() }
}

/** Long enough for every promise already settled to be followed. */
const settle = () => new Promise((done) => setTimeout(done, 5))

let parts: typeof import('./lazy')

beforeEach(async () => {
  vi.resetModules()
  vi.stubGlobal('window', { requestIdleCallback: true })
  vi.stubGlobal('requestIdleCallback', (run: () => void) => run())
  parts = await import('./lazy')
})

afterEach(() => vi.unstubAllGlobals())

test('what opens later comes one part at a time, and one that fails does not hold the others', async () => {
  const [first, second, third] = [held(), held(), held()]
  for (const { load } of [first, second, third]) parts.later(load)
  parts.fetchRest()
  await vi.waitFor(() => expect(first.load).toHaveBeenCalledOnce())
  await settle()
  expect(second.load).not.toHaveBeenCalled()

  first.fail()
  await vi.waitFor(() => expect(second.load).toHaveBeenCalledOnce())
  expect(third.load).not.toHaveBeenCalled()
  second.come()
  await vi.waitFor(() => expect(third.load).toHaveBeenCalledOnce())
})

test('what the screen asks for goes ahead of the parts that can wait', async () => {
  const [first, second, asked] = [held(), held(), held()]
  parts.later(first.load)
  parts.later(second.load)
  const ask = parts.lazy(asked.load)
  parts.fetchRest()
  await vi.waitFor(() => expect(first.load).toHaveBeenCalledOnce())

  void ask()
  await vi.waitFor(() => expect(asked.load).toHaveBeenCalledOnce())
  first.come()
  await settle()
  expect(second.load).not.toHaveBeenCalled()
  asked.come()
  await vi.waitFor(() => expect(second.load).toHaveBeenCalledOnce())
})
