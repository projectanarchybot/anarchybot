/** The ready things as the person has them: which they already put, and what each still needs. */

import { choosable } from '../lib/agents'
import type { App } from '../lib/app.svelte'
import { plain } from '../lib/mention'
import { t } from '../lib/page-texts'
import type { ReadyBot, Workspace } from '../lib/protocol'
import { botCards, taskCards, type ReadyCardData } from './catalogue'
import { r } from './words'

export class Shelf {
  readonly #app: App
  readonly #workspace: () => Workspace
  readonly #tasks = taskCards()
  #bots = $state.raw<ReadyBot[]>([])
  /** Set once the server said which bots are ready, or that it can not say. */
  complete = $state(false)
  /** The names of what the person already has, of each kind. */
  #routines = $state.raw<string[]>([])
  #automations = $state.raw<string[]>([])
  #flows = $state.raw<string[]>([])

  readonly cards: ReadyCardData[] = $derived.by(() => [...botCards(this.#bots), ...this.#tasks])
  readonly #jobs = $derived.by(() => new Set(choosable(this.#workspace().agents).map((one) => plain(one.role))))

  /** Made while a component is being set up, which is where its effects live. */
  constructor(app: App, workspace: () => Workspace) {
    this.#app = app
    this.#workspace = workspace

    app.ask({ type: 'readyBots' }).then(
      (latest) => {
        this.#bots = latest
        this.complete = true
      },
      () => (this.complete = true),
    )

    $effect(() => {
      void workspace().routinesRev
      app.ask({ type: 'routines' }).then(
        (latest) => (this.#routines = latest.list.map((one) => one.name)),
        () => {},
      )
    })

    $effect(() => {
      void workspace().automationsRev
      app.ask({ type: 'automations' }).then(
        (latest) => (this.#automations = latest.list.map((one) => one.name)),
        () => {},
      )
    })

    $effect(() => {
      void workspace()
      app.ask({ type: 'flows' }).then(
        (latest) => (this.#flows = latest.map((one) => one.name)),
        () => {},
      )
    })
  }

  owned(card: ReadyCardData): boolean {
    if (card.bot) return card.jobs.some((job) => this.#jobs.has(plain(job)))
    return { routine: this.#routines, automation: this.#automations, flow: this.#flows }[card.kind].includes(card.title)
  }

  /** A thing that reads an app not linked yet is put all the same, and says so. */
  needs({ reach }: ReadyCardData): string[] {
    const { linked } = this.#app
    return [reach.calendar && !linked.calendar && t.apps.agenda, reach.mail && !linked.mail && t.apps.email].flatMap((name) => (name ? [r.needs(name)] : []))
  }
}
