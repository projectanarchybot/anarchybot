import type { App } from '../lib/app.svelte'
import type { ConversationView } from '../lib/conversation.svelte'
import { t } from '../lib/page-texts'
import { Refusal } from '../lib/protocol'
import { why } from '../lib/refusal'

/** The line of a menu that keeps a message at hand, or lets it go. */
export function pinItem(app: App, conversation: ConversationView, messageId: string) {
  const pinned = conversation.pins.includes(messageId)
  return {
    name: pinned ? t.inside.unpin : t.inside.pin,
    chosen: () => {
      conversation.notice = undefined
      app.ask({ type: 'pin', conversationId: conversation.id, messageId, pinned: !pinned }).catch((error: unknown) => {
        conversation.notice = error instanceof Refusal && error.reason === 'noRoom' ? t.inside.pinsFull : why(error)
      })
    },
  }
}
