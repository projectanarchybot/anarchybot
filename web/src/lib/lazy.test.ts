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

test('what opens later comes only after what the first screen asked for, and all at once', async () => {
  const [first, second, asked] = [held(), held(), held()]
  parts.later(first.load)
  parts.later(second.load)
  void parts.lazy(asked.load)()
  const all = parts.fetchRest()
  await vi.waitFor(() => expect(asked.load).toHaveBeenCalledOnce())
  await settle()
  expect(first.load).not.toHaveBeenCalled()

  asked.come()
  await vi.waitFor(() => expect(second.load).toHaveBeenCalledOnce())
  expect(first.load).toHaveBeenCalledOnce()
  first.fail()
  second.come()
  await all
})

test('what the screen asks for while the browser is busy still goes ahead', async () => {
  const idle = vi.fn<(run: () => void) => void>()
  vi.stubGlobal('requestIdleCallback', idle)
  const [first, asked] = [held(), held()]
  parts.later(first.load)
  void parts.fetchRest()
  await vi.waitFor(() => expect(idle).toHaveBeenCalledOnce())

  void parts.lazy(asked.load)()
  idle.mock.calls[0]?.[0]()
  await vi.waitFor(() => expect(asked.load).toHaveBeenCalledOnce())
  await settle()
  expect(first.load).not.toHaveBeenCalled()
  asked.come()
  await vi.waitFor(() => expect(first.load).toHaveBeenCalledOnce())
})
