import { tell } from '../conversation/tell'
import type { App } from '../lib/app.svelte'
import type { ConversationView } from '../lib/conversation.svelte'
import { t } from '../lib/page-texts'
import { Refusal } from '../lib/protocol'
import { why } from '../lib/refusal'

/** The line of a menu that keeps a message among the favourites of the person, or takes it out. */
export function favouriteItem(app: App, conversation: ConversationView, messageId: string) {
  const kept = conversation.favourites.includes(messageId)
  return {
    name: kept ? t.favourite.leave : t.favourite.keep,
    chosen: () => void tell(app, conversation, { type: 'favourite', conversationId: conversation.id, messageId, on: !kept }),
  }
}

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
