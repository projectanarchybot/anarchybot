import type { App } from '../lib/app.svelte'
import type { ConversationView } from '../lib/conversation.svelte'
import type { ConversationQuestion } from '../lib/protocol'
import { why } from '../lib/refusal'

/** Asks for something to be done in a conversation, which says there why it could not. `false` then. */
export function tell(app: App, conversation: ConversationView, question: ConversationQuestion): Promise<boolean> {
  conversation.notice = undefined
  return app.ask(question).then(
    () => true,
    (error: unknown) => {
      conversation.notice = why(error)
      return false
    },
  )
}
