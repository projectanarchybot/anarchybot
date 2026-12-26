import type { App } from './app.svelte'
import type { Away } from './protocol'

/** How the person stands with being away and answering for who is, asked again as it changes. */
export function watchAway(app: App): { readonly now: Away | undefined } {
  let away = $state.raw<Away>()
  $effect(() => {
    void app.awayRev
    app.ask({ type: 'away' }).then(
      (latest) => (away = latest),
      () => {},
    )
  })
  return {
    get now() {
      return away
    },
  }
}
