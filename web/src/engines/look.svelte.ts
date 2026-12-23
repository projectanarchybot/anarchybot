import type { App } from '../lib/app.svelte'

/** How often a tool still to be installed is looked for. */
const LOOK_EVERY_MS = 5000

/** Has the screen move on by itself once a tool is installed. Called where a component starts. */
export function lookForTools(app: App) {
  const missing = $derived(app.settings?.engines.some((one) => !one.installed) === true)
  $effect(() => {
    if (!missing) return
    const timer = setInterval(() => {
      if (document.visibilityState === 'visible') void app.change({ type: 'settings' }).catch(() => {})
    }, LOOK_EVERY_MS)
    return () => clearInterval(timer)
  })
}
