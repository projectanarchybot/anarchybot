/** The folders of routines and automations, arranged as the server does. */
import type { FolderChange, ListFolder } from '../protocol'
import { replaced, without } from './settings'

/** `order` with `one` taken out and put ahead of `before`, or last when that is not there. */
function placed<T>(order: T[], one: T, before?: T): T[] {
  const rest = order.filter((other) => other !== one)
  const at = before === undefined ? -1 : rest.indexOf(before)
  return rest.toSpliced(at < 0 ? rest.length : at, 0, one)
}

export function arrangedFolders(folders: ListFolder[], change: FolderChange): ListFolder[] {
  if (change.do === 'save') {
    const known = folders.find((one) => one.id === change.id)
    return replaced(folders, { items: [], ...known, id: change.id, name: change.name })
  }
  if (change.do === 'remove') return without(folders, change.id)
  if (change.do === 'move') {
    const byId = new Map(folders.map((one) => [one.id, one]))
    const before = change.before === undefined ? undefined : byId.get(change.before)
    const moved = byId.get(change.id)
    return moved ? placed(folders, moved, before) : folders
  }
  const { item, folder, before } = change
  return folders.map((one) => {
    const items = one.items.filter((other) => other !== item)
    return { ...one, items: one.id === folder ? placed(items, item, before) : items }
  })
}
