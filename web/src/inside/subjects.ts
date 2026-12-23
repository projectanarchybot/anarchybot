import type { ConversationSummary } from '../lib/protocol'

/** The conversations one bot has alone: the first of them, its main one, and the others, latest first. */
export function subjectsOf(conversations: ConversationSummary[], agentId: string) {
  const mine = conversations.filter((one) => one.agentIds.length === 1 && one.agentIds[0] === agentId)
  const main = mine.find((one) => one.first)
  const others = mine.filter((one) => one !== main).sort((one, other) => (other.updatedAt ?? 0) - (one.updatedAt ?? 0))
  return { main, others, count: mine.length }
}
