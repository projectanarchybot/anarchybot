import type { ConversationView } from '../lib/conversation.svelte'
import { t } from '../lib/page-texts'
import type { Attachment } from '../lib/protocol'

/** One line of a message's menu for each photo that went with it or that a bot made under it. */
export function photoItems(conversation: ConversationView, messageId: string, choose: (photo: Attachment) => void) {
  const photos = conversation.attachments.filter((one) => one.kind === 'image' && (one.messageId === messageId || one.made?.message === messageId))
  return photos.map((photo, at) => ({ name: t.marks.open(photos.length > 1 ? at + 1 : 0), icon: 'image' as const, chosen: () => choose(photo) }))
}
