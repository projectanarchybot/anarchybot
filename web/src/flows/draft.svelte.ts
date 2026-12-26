/** A flow as it is being changed on screen. Nothing of it reaches the server before it is saved. */
import { Asking } from '../lib/asking.svelte'
import type { App } from '../lib/app.svelte'
import type { Flow, OnFail, PathStep } from '../lib/protocol'
import { spelled, written, type Step } from './path'

const keptAs = (name: string, steps: Step[], { retries, hand }: OnFail): string => JSON.stringify([name, written(steps), retries, hand])

export class FlowDraft {
  readonly id: string
  readonly saving = new Asking()
  name = $state('')
  steps = $state<Step[]>([])
  /** What is done when a step of it fails. */
  onFail = $state<OnFail>({ retries: 0, hand: false })
  /** The step whose panel is open. */
  chosen = $state<number>()
  /** It is not on the server yet. */
  fresh = $state(false)
  proposed = $state(false)
  paused = $state(false)
  #saved = $state.raw('')

  constructor(flow: Flow, fresh: boolean) {
    this.id = flow.id
    this.fresh = fresh
    this.proposed = flow.proposed === true
    this.paused = flow.paused === true
    this.name = flow.name
    this.steps = spelled(structuredClone(flow.steps))
    if (flow.onFail) this.onFail = { ...flow.onFail }
    this.#saved = keptAs(flow.name, this.steps, this.onFail)
    this.chosen = fresh ? 0 : undefined
  }

  get dirty(): boolean {
    return keptAs(this.name, this.steps, this.onFail) !== this.#saved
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
    const onFail = $state.snapshot(this.onFail)
    const rules = onFail.retries > 0 || onFail.hand ? onFail : undefined
    const done = await this.saving.run(async () => onchange(await app.ask({ type: 'putFlow', id: this.id, name, steps, onFail: rules })))
    if (!done) return false
    this.name = name
    this.#saved = keptAs(name, spelled(steps), onFail)
    this.fresh = false
    return true
  }

  async remove(app: App, onchange: (flows: Flow[]) => void): Promise<boolean> {
    const done = await this.saving.run(async () => onchange(await app.ask({ type: 'removeFlow', id: this.id })))
    // Nothing left to keep from being lost.
    if (done) this.#saved = keptAs(this.name, this.steps, this.onFail)
    return done
  }

  /** Has it wait, or go on. What was changed here and not saved stays as it is. */
  async pause(app: App, paused: boolean, onchange: (flows: Flow[]) => void) {
    if (await this.saving.run(async () => onchange(await app.ask({ type: 'pauseFlow', id: this.id, paused })))) this.paused = paused
  }

  async accept(app: App, onchange: (flows: Flow[]) => void) {
    if (await this.saving.run(async () => onchange(await app.ask({ type: 'acceptFlow', id: this.id })))) this.proposed = false
  }
}
