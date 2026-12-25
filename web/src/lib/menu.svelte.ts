/**
 * Whether the menu is folded into the bar of apps: as the person last chose on this device, and
 * before they choose, by the width of the window.
 */
import { MediaQuery } from 'svelte/reactivity'
import { remembered } from './storage'

const KEY = 'folded'
/** From here on the open menu leaves room for the page beside it. */
const roomy = new MediaQuery('width >= 1280px')
let chosen = $state(remembered.read(KEY))

export const folded = (): boolean => (chosen === undefined ? !roomy.current : chosen === 'yes')

export function fold(yes: boolean): void {
  chosen = yes ? 'yes' : 'no'
  remembered.write(KEY, chosen)
}

/** Set as the person folds or unfolds, so that the button that undoes it takes the focus. */
let handing = false

export function toggle(yes: boolean): void {
  handing = true
  fold(yes)
}

/** Around that button: the one pressed goes away with the menu it was in. */
export function takesFocus(holder: HTMLElement): void {
  if (!handing) return
  handing = false
  holder.querySelector('button')!.focus()
}
