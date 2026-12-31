import { SvelteSet } from 'svelte/reactivity'
import { remembered } from '../lib/storage'

/** The folders of a list that are shut, which is kept on this device alone. */
export function shutFolders(list: string, ids: () => string[]) {
  const shut = new SvelteSet<string>()
  const key = (id: string) => `${list}:${id}`
  $effect.pre(() => {
    for (const id of ids()) if (remembered.read(key(id))) shut.add(id)
  })

  function turn(id: string) {
    const shutting = !shut.has(id)
    if (shutting) shut.add(id)
    else shut.delete(id)
    remembered.write(key(id), shutting ? 'shut' : undefined)
  }

  return { isShut: (id: string) => shut.has(id), turn }
}
