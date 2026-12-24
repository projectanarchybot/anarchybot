import { expect, test } from 'vitest'
import { inMemory, type Kept } from './keep'
import { Sender } from './sender'

const piece = (number: number) => ({ id: 'a', number, sound: new Blob() })

async function kept(count: number): Promise<Kept> {
  const kept = inMemory()
  for (let number = 0; number < count; number++) await kept.put(piece(number))
  return kept
}

test('a network down for ten minutes loses nothing, and the pieces go in order', async () => {
  const waiting = await kept(20)
  const sent: number[] = []
  let now = 0
  const sender = new Sender(
    'a',
    waiting,
    async ({ number }) => {
      if (now < 10 * 60_000) throw new Error('offline')
      sent.push(number)
      return 204
    },
    async (ms) => void (now += ms),
  )
  expect(await sender.all()).toBe('sent')
  expect(sent).toEqual(Array.from({ length: 20 }, (_, number) => number))
})

test('a slow hearing takes one at a time, with what comes meanwhile', async () => {
  const waiting = await kept(1)
  const sent: number[] = []
  let hearing = 0
  const sender = new Sender(
    'a',
    waiting,
    async ({ number }) => {
      expect(++hearing).toBe(1)
      if (number < 3) {
        await waiting.put(piece(number + 1))
        void sender.all()
      }
      await Promise.resolve()
      sent.push(number)
      hearing--
      return 204
    },
    async () => {},
  )
  await sender.all()
  expect(sent).toEqual([0, 1, 2, 3])
})

test('what can never be heard is let go, and notes that are gone end the sending', async () => {
  const statuses = [422, 503, 204, 404]
  const waiting = await kept(3)
  const sender = new Sender('a', waiting, async () => statuses.shift()!, async () => {})
  expect(await sender.all()).toBe('gone')
  expect(await waiting.next('a')).toEqual(piece(2))
})
