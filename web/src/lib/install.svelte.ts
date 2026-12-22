/** Putting the page on the device as an app of its own. Loaded at the start, so that the browser's offer is not missed. */

type Offer = Event & { prompt: () => Promise<unknown> }

let offer = $state.raw<Offer>()
let installed = $state(matchMedia('(display-mode: standalone)').matches)

addEventListener('beforeinstallprompt', (event) => {
  event.preventDefault()
  offer = event as Offer
})
addEventListener('appinstalled', () => {
  installed = true
  offer = undefined
})

/** iPadOS says it is a Mac, but a Mac has no touch. */
export const isIphone = /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)

export const install = {
  /** Open as an app of its own already. */
  get installed() {
    return installed
  },
  /** Whether the browser can be asked to install it. */
  get offered() {
    return offer !== undefined
  },
  /** Only answers to a click of the person, and only once for each offer. */
  async ask(): Promise<void> {
    const asked = offer
    offer = undefined
    await asked?.prompt()
  },
}
