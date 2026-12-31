import type { App } from './app.svelte'
import type { Away } from './protocol'

/** How the person stands with being away and answering for who is, asked again as it changes. */
export function watchAway(app: App): { readonly now: Away | undefined; again: () => Promise<void> } {
  let away = $state.raw<Away>()
  /** Without an answer, what was known stays. */
  const again = () =>
    app.ask({ type: 'away' }).then(
      (latest) => void (away = latest),
      () => {},
    )
  $effect(() => {
    void app.awayRev
    void again()
  })
  return {
    get now() {
      return away
    },
    again,
  }
}
