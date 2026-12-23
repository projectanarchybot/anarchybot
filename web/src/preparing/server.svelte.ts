import { onMount } from 'svelte'
import { useApp } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import { whole } from '../lib/format'
import type { Computer, Places, Upkeep } from '../lib/protocol'

export const SYSTEMS = { linux: 'Linux', macos: 'macOS', windows: 'Windows' } as const

export const gigabytes = (bytes: number): string => `${whole.format(bytes / 2 ** 30)} GB`

/** What the steps, and the card beside them, know of the server. Made where a component starts. */
export class ServerState {
  app = useApp()
  computer = $state.raw<Computer>()
  upkeep = $state.raw<Upkeep>()
  places = $state.raw<Places>()
  /** What is read and what moves on are apart, so that neither waits for the other. */
  looking = new Asking()
  moving = new Asking()

  constructor() {
    onMount(() => void this.look())
  }

  /** Each part is shown as it comes: looking for the internet takes longer than the rest. */
  look(): Promise<boolean> {
    return this.looking.run(() =>
      Promise.all([
        this.app.change({ type: 'settings' }),
        this.app.ask({ type: 'places' }).then((places) => (this.places = places)),
        this.app.ask({ type: 'upkeep' }).then((upkeep) => (this.upkeep = upkeep)),
        this.app.ask({ type: 'computer' }).then((computer) => (this.computer = computer)),
      ]),
    )
  }

  /** Every tab is told by the server, and shows the step it says. */
  go = (step: number): Promise<boolean> => this.moving.run(() => this.app.ask({ type: 'prepare', step }))
}
