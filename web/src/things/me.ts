/** Who the history calls the person at this tab, and the others that share the things. */
import type { App } from '../lib/app.svelte'

const OWNER = 'owner'

export function namesOf(app: App): { mine: (by: string) => boolean; others: string[] } {
  const me = app.workspace?.me?.id ?? OWNER
  const people = app.workspace?.people ?? []
  const own = people.find((one) => one.id === me)?.name
  return {
    mine: (by) => by === me || by === own,
    others: people.filter((one) => one.id !== me).map((one) => one.name),
  }
}
