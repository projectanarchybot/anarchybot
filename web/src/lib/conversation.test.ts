import { expect, it } from 'vitest'
import { ConversationView, GROUP, PAGE } from './conversation.svelte'

it('keeps an answer still being written when it forgets what is older', () => {
  const mine = (n: number) => ({ id: `m${n}`, at: n, text: 'oi' })
  const messages = [mine(0), { ...mine(1), agentId: 'nina', open: true as const }, ...Array.from({ length: PAGE + 3 }, (_, n) => mine(n + 2))]
  const conversation = new ConversationView({ id: 'c', title: '', agentIds: [], messages, hasOlder: false, activities: [] })

  conversation.trim()

  expect(conversation.messages[0]?.id).toBe('m1')
  expect(conversation.messages).toHaveLength(PAGE + 4)
  expect(conversation.hasOlder).toBe(true)
})

it('keeps each message in the group it was drawn in, whatever comes before or after', () => {
  const mine = (n: number) => ({ id: `m${n}`, at: n, text: 'oi' })
  const many = (from: number, count: number) => Array.from({ length: count }, (_, n) => mine(from + n))
  const view = (messages: ReturnType<typeof many>) => ({ id: 'c', title: '', agentIds: [], messages, hasOlder: true, activities: [] })
  const conversation = new ConversationView(view(many(100, GROUP - 1)))
  const groups = () => [...new Set(conversation.messages.map((message) => message.group))]

  conversation.add(mine(100 + GROUP - 1))
  conversation.add(mine(100 + GROUP))
  conversation.addOlder(many(0, 15), false)

  expect(groups()).toEqual([-1, 0, 1])
  expect(conversation.messages.filter((message) => message.group === 0)).toHaveLength(GROUP)
  // What the server tells again stays where it was, and what is new goes with the last of it.
  conversation.replace(view([...many(100 + GROUP - 2, 3), mine(100 + GROUP + 1)]))
  expect(conversation.messages.map((message) => message.group)).toEqual([0, 0, 1, 1])
})

it('splits what comes at once into groups of the same size, older pages too', () => {
  const many = (from: number, count: number) => Array.from({ length: count }, (_, n) => ({ id: `m${from + n}`, at: from + n, text: 'oi' }))
  const conversation = new ConversationView({ id: 'c', title: '', agentIds: [], messages: many(100, GROUP + 1), hasOlder: true, activities: [] })

  conversation.addOlder(many(0, 2 * GROUP + 1), false)

  const sizes = [-3, -2, -1, 0, 1].map((group) => conversation.messages.filter((message) => message.group === group).length)
  expect(sizes).toEqual([1, GROUP, GROUP, GROUP, 1])
})

it('lets whole groups go from what is on screen, when it can', () => {
  const mine = (n: number) => ({ id: `m${n}`, at: n, text: 'oi' })
  const conversation = new ConversationView({ id: 'c', title: '', agentIds: [], messages: [mine(0)], hasOlder: false, activities: [] })
  for (let n = 1; n < 350; n++) conversation.add(mine(n))

  conversation.trim(100, true)

  expect(conversation.messages[0]?.id).toBe('m250')
})
