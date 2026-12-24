import { canCopy, copy } from '../lib/clipboard'
import { t } from '../lib/page-texts'
import { conversationHref } from '../lib/route'
import { more } from '../ui/moreIcons'

/** The whole address of a conversation, or of a message in it, for who may see it. */
export const linkTo = (conversationId: string, messageId?: string): string =>
  `${location.origin}${location.pathname}${conversationHref(conversationId)}${messageId ? `/${encodeURIComponent(messageId)}` : ''}`

/** The line of the menu of a message that copies its address. `copied` is called once it was. */
export const linkItems = (conversationId: string, messageId: string, copied: () => void) =>
  canCopy
    ? [{ name: t.kept.copyLink, icon: more.link, chosen: () => void copy(linkTo(conversationId, messageId)).then((done) => done && copied()) }]
    : []
