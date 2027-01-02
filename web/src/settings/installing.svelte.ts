/** What there is to install here: told by the card of installing and by the search that leads to it. */
import { install, isIphone } from '../lib/install.svelte'
import type { PhoneInstall } from '../lib/protocol'

// A server that does not say has nothing.
let links = $state.raw<PhoneInstall>()

export const installing = {
  look(): void {
    fetch('/app/android/install')
      .then((said) => (said.ok ? (said.json() as Promise<PhoneInstall>) : undefined))
      .then((said) => (links = said))
      .catch(() => undefined)
  },
  /** Offered only where there is something for a phone to open: an iPhone has no app to download. */
  get phone(): PhoneInstall | undefined {
    return !isIphone && (links?.android || links?.iphone) ? links : undefined
  },
  /**
   * Where the browser offers nothing and this device has no app to download, there is no card:
   * nothing is ever to be done by hand in its place.
   */
  get card(): boolean {
    return install.installed || install.offered || installing.phone !== undefined
  },
}
