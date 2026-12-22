import { expect, it } from 'vitest'
import { ConversationView, PAGE } from './conversation.svelte'

it('keeps an answer still being written when it forgets what is older', () => {
  const mine = (n: number) => ({ id: `m${n}`, at: n, text: 'oi' })
  const messages = [mine(0), { ...mine(1), agentId: 'nina', open: true as const }, ...Array.from({ length: PAGE + 3 }, (_, n) => mine(n + 2))]
  const conversation = new ConversationView({ id: 'c', title: '', agentIds: [], messages, hasOlder: false, activities: [] })

  conversation.trim()

  expect(conversation.messages[0]?.id).toBe('m1')
  expect(conversation.messages).toHaveLength(PAGE + 4)
  expect(conversation.hasOlder).toBe(true)
})
