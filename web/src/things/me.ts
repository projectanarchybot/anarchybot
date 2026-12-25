/** Who the history calls the person at this tab, and the others that share the things. */
import type { App } from '../lib/app.svelte'

const OWNER = 'owner'

export function namesOf(app: App): { mine: (by: string) => boolean; others: string[]; people: { id: string; name: string }[] } {
  const me = app.workspace?.me?.id ?? OWNER
  const people = app.workspace?.people ?? []
  const own = people.find((one) => one.id === me)?.name
  const rest = people.filter((one) => one.id !== me)
  return {
    mine: (by) => by === me || by === own,
    others: rest.map((one) => one.name),
    people: rest,
  }
}
