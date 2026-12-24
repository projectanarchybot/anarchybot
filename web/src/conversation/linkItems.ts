import { canCopy, copy } from '../lib/clipboard'
import { t } from '../lib/page-texts'
import { linkTo } from '../lib/route'
import { more } from '../ui/moreIcons'

/** The line of the menu of a message that copies its address. `copied` is called once it was. */
export const linkItems = (conversationId: string, messageId: string, copied: () => void) =>
  canCopy
    ? [{ name: t.conversationMenu.copyLink, icon: more.link, chosen: () => void copy(linkTo(conversationId, messageId)).then((done) => done && copied()) }]
    : []
