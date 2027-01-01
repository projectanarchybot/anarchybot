import type { App } from '../lib/app.svelte'
import type { ChatBot, Notices, NoticeWay } from '../lib/protocol'

/** The chats by the names their companies give them. */
export const chatNames: Record<Exclude<NoticeWay, 'push'>, string> = { telegram: 'Telegram', whatsapp: 'WhatsApp', slack: 'Slack', discord: 'Discord' }

export const botOf = (notices: Notices, way: 'slack' | 'discord'): ChatBot | undefined => (way === 'slack' ? notices.slackBot : notices.discordBot)

/** How often the server is asked again while something done in a chat is awaited. */
const ASK_AGAIN_MS = 2000

/** Asks the server again how things stand, until the returned function is called. */
export function askingAgain(app: App): () => void {
  const timer = setInterval(() => void app.change({ type: 'settings' }).catch(() => {}), ASK_AGAIN_MS)
  return () => clearInterval(timer)
}

/** As an attachment: what takes the focus and is read aloud, where what held it is gone. */
export function takeFocus(node: HTMLElement): void {
  // A line of text takes it only once told to, and stays out of the way of the Tab key.
  if (node.tabIndex < 0) node.tabIndex = -1
  node.focus()
}
