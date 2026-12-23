/** What the search lists besides messages: the bots called by name, what is left to read and what is pinned. */
import { choosable, conversationWith } from '../lib/agents'
import { plain } from '../lib/mention'
import { t } from '../lib/page-texts'
import type { Agent, Arrangement, ConversationSummary, Workspace } from '../lib/protocol'
import { conversationHref, newConversationHref } from '../lib/route'

export type Line = { key: string; agent: Agent | undefined; title: string; note: string; href: string; unread: boolean }

/** The bots whose name begins with what comes after the @, without accents nor capitals. */
export function botLines(workspace: Workspace, name: string): Line[] {
  const wanted = plain(name)
  return choosable(workspace.agents)
    .filter((agent) => plain(agent.name).startsWith(wanted))
    .map((agent) => {
      const conversation = conversationWith(workspace, agent.id)
      return {
        key: agent.id,
        agent,
        title: t.contacts.talkTo(agent.name),
        note: t.contacts.opens,
        href: conversation ? conversationHref(conversation.id) : newConversationHref(agent.id),
        unread: false,
      }
    })
}

/** The conversations marked to be read, or those of what is pinned, that have what was typed. */
export function keptLines(workspace: Workspace, order: Arrangement, which: 'unread' | 'pinned', typed: string): Line[] {
  const pinned = new Set([
    ...order.groups,
    ...order.bots.filter((one) => one.pinned).flatMap((one) => conversationWith(workspace, one.id)?.id ?? []),
  ])
  const chosen = which === 'unread' ? new Set(order.unread) : pinned
  const agentOf = (id: string) => workspace.agents.find((agent) => agent.id === id)
  const line = (conversation: ConversationSummary): Line => {
    const agents = conversation.agentIds.flatMap((id) => agentOf(id) ?? [])
    return {
      key: conversation.id,
      agent: agents[0],
      title: conversation.title,
      note: [agents.map((agent) => agent.name).join(', '), conversation.latest].filter(Boolean).join(', '),
      href: conversationHref(conversation.id),
      unread: order.unread?.includes(conversation.id) ?? false,
    }
  }
  const wanted = plain(typed)
  return workspace.conversations
    .filter((conversation) => chosen.has(conversation.id))
    .map(line)
    .filter(({ title, note }) => plain(`${title} ${note}`).includes(wanted))
}
