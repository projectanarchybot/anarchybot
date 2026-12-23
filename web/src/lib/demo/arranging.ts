/** The order of the lists as the imitated server keeps it, by the rules of the real one. */
import { choosable } from '../agents'
import { inOrder } from '../arranged'
import type { Arrangement, Question, Workspace } from '../protocol'

type Asked = Extract<Question, { type: 'arrange' }>

export function arranged(order: Arrangement, workspace: Workspace, { kind, id, pinned, before }: Asked): Arrangement {
  const main = workspace.modes?.find((one) => one.personId === (workspace.me?.id ?? 'owner'))?.assistantId
  const bots = choosable(workspace.agents).filter((one) => one.id !== main)
  const rows = {
    bot: inOrder(bots, (one) => one.id, order.bots.map((one) => one.id)).map((one) => ({
      id: one.id,
      pinned: order.bots.some((kept) => kept.pinned && kept.id === one.id),
    })),
    group: order.groups.map((one) => ({ id: one, pinned: true })),
    app: order.apps.map((one) => ({ id: one, pinned: true })),
    made: (order.made ?? []).map((one) => ({ id: one, pinned: true })),
    unread: (order.unread ?? []).map((one) => ({ id: one, pinned: true })),
  }[kind]
  const list = rows.filter((one) => one.id !== id)
  if (kind === 'bot' || pinned) {
    const top = list.filter((one) => one.pinned).length
    const [first, last] = pinned ? [0, top] : [top, list.length]
    const wanted = list.findIndex((one) => one.id === before)
    list.splice(Math.min(Math.max(wanted < 0 ? last : wanted, first), last), 0, { id, pinned })
  }
  if (kind === 'bot') return { ...order, bots: list }
  const key = ({ group: 'groups', app: 'apps', made: 'made', unread: 'unread' } as const)[kind]
  return { ...order, [key]: list.map((one) => one.id) }
}
