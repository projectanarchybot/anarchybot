/** The order of the lists as the imitated server keeps it, by the rules of the real one. */
import { choosable } from '../agents'
import { inOrder } from '../arranged'
import type { Arrangement, Question, OwnWay, OwnWayChange, Workspace } from '../protocol'

type Asked = Extract<Question, { type: 'arrange' }>

const HOUR = 60 * 60_000

export function muted(order: Arrangement, { id, lasting }: Extract<Question, { type: 'mute' }>, now: number): Arrangement {
  const others = (order.muted ?? []).filter((one) => one.id !== id)
  if (!lasting) return { ...order, muted: others }
  const until = { hour: now + HOUR, today: new Date(now).setHours(24, 0, 0, 0), always: undefined }[lasting]
  return { ...order, muted: [...others, { id, until }] }
}

export function shelved(order: Arrangement, { agentId, folderId }: Extract<Question, { type: 'shelve' }>): Arrangement {
  const others = (order.shelved ?? []).filter((one) => one.id !== agentId)
  return { ...order, shelved: folderId ? [...others, { id: agentId, folder: folderId }] : others }
}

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

export function changedWay(way: OwnWay = {}, { opens, keys = {}, sounds, sound, home }: OwnWayChange): OwnWay {
  const kept = Object.entries({ ...way.keys, ...keys }).flatMap(([action, combo]) => (combo ? [[action, combo]] : []))
  return {
    opens: opens === 'inicio' ? undefined : (opens ?? way.opens),
    keys: Object.fromEntries(kept),
    sounds: sounds ?? way.sounds,
    sound: sound ?? way.sound,
    home: home ?? way.home,
  }
}
