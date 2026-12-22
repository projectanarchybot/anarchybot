import type { App } from '../lib/app.svelte'
import { latest } from '../lib/latest.svelte'

/** The skills and their suggestions, asked again whenever they change. Called while a component is being made. */
export const latestSkills = (app: App, revision: () => number | undefined) =>
  latest(() => {
    void revision()
    return () => app.ask({ type: 'skills' })
  })
