import type { useApp } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import type { Routines } from '../lib/protocol'

/** What the person says of what a routine learned, and what went wrong with saying it. */
export class RecipeAnswer extends Asking {
  constructor(
    private app: ReturnType<typeof useApp>,
    private onchange: (routines: Routines) => void,
  ) {
    super()
  }

  say(id: string, keep: boolean): void {
    void this.run(async () => this.onchange(await this.app.ask({ type: 'answerRecipe', id, keep })))
  }
}
