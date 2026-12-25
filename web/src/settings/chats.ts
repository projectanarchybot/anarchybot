import type { ChatBot, Notices, NoticeWay } from '../lib/protocol'

/** The chats by the names their companies give them. */
export const chatNames: Record<Exclude<NoticeWay, 'push'>, string> = { telegram: 'Telegram', whatsapp: 'WhatsApp', slack: 'Slack', discord: 'Discord' }

export const botOf = (notices: Notices, way: 'slack' | 'discord'): ChatBot | undefined => (way === 'slack' ? notices.slackBot : notices.discordBot)
