import type { Conversation, Message } from './protocol'

/** A conversation that begins with this message. */
export function begin(id: string, agentIds: string[], message: Message): Conversation {
  const title = message.text.split('\n', 1)[0] ?? message.text
  return { id, title, agentIds, messages: [message], hasOlder: false, activities: [], attachments: [] }
}
