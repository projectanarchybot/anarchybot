/** A flow as it is being changed on screen. Nothing of it reaches the server before it is saved. */
import { Asking } from '../lib/asking.svelte'
import type { App } from '../lib/app.svelte'
import type { Flow, PathStep } from '../lib/protocol'
import { spelled, written, type Step } from './path'

const keptAs = (name: string, steps: Step[]): string => JSON.stringify([name, written(steps)])

export class FlowDraft {
  readonly id: string
  readonly saving = new Asking()
  name = $state('')
  steps = $state<Step[]>([])
  /** The step whose panel is open. */
  chosen = $state<number>()
  /** It is not on the server yet. */
  fresh = $state(false)
  proposed = $state(false)
  #saved = $state.raw('')

  constructor(flow: Flow, fresh: boolean) {
    this.id = flow.id
    this.fresh = fresh
    this.proposed = flow.proposed === true
    this.name = flow.name
    this.steps = spelled(structuredClone(flow.steps))
    this.#saved = keptAs(flow.name, this.steps)
    this.chosen = fresh ? 0 : undefined
  }

  get dirty(): boolean {
    return keptAs(this.name, this.steps) !== this.#saved
  }

  /** Some step still waits for the person to say which bot does it. */
  get unchosen(): boolean {
    return this.steps.some((step) => step.agentId === '')
  }

  /** The steps as they are now, to be drawn or sent. */
  get plan(): PathStep[] {
    return written($state.snapshot(this.steps))
  }

  /** Puts the steps as a change left them, with `chosen` open. */
  change(steps: Step[], chosen?: number) {
    this.steps = steps
    this.chosen = chosen
  }

  async save(app: App, onchange: (flows: Flow[]) => void): Promise<boolean> {
    if (this.unchosen) return false
    const name = this.name.trim()
    const steps = this.plan
    const done = await this.saving.run(async () => onchange(await app.ask({ type: 'putFlow', id: this.id, name, steps })))
    if (!done) return false
    this.name = name
    this.#saved = keptAs(name, spelled(steps))
    this.fresh = false
    return true
  }

  async remove(app: App, onchange: (flows: Flow[]) => void): Promise<boolean> {
    const done = await this.saving.run(async () => onchange(await app.ask({ type: 'removeFlow', id: this.id })))
    // Nothing left to keep from being lost.
    if (done) this.#saved = keptAs(this.name, this.steps)
    return done
  }

  async accept(app: App, onchange: (flows: Flow[]) => void) {
    if (await this.saving.run(async () => onchange(await app.ask({ type: 'acceptFlow', id: this.id })))) this.proposed = false
  }
}
