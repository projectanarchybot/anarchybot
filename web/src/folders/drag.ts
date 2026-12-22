import { takesDrop } from '../lib/drop'

const CONVERSATION = 'application/x-anarchy-conversation'

/** A conversation picked up with the mouse. */
export const carry = (event: DragEvent, conversationId: string) => event.dataTransfer?.setData(CONVERSATION, conversationId)

/** Takes a conversation let go over an element. */
export const takesConversation = (take: (conversationId: string) => void) => (element: HTMLElement) => {
  const events = new AbortController()
  takesDrop(element, CONVERSATION, (data) => take(data.getData(CONVERSATION)), events.signal)
  return () => events.abort()
}
