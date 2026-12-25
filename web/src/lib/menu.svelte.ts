/**
 * Whether the menu is folded into the bar of apps: as the person last chose on this device, and
 * before they choose, by the width of the window and the page.
 */
import { MediaQuery } from 'svelte/reactivity'
import { remembered } from './storage'

const KEY = 'folded'
/** From here on the open menu leaves room for the page beside it. */
const roomy = new MediaQuery('width >= 1280px')
let chosen = $state(remembered.read(KEY))

/** `talking`: on a page of a conversation, whose lists stay beside it on any width. */
export const folded = (talking: boolean): boolean => (chosen === undefined ? !roomy.current && !talking : chosen === 'yes')

function fold(yes: boolean): void {
  chosen = yes ? 'yes' : 'no'
  remembered.write(KEY, chosen)
}

/** The conversations asked for in the folded bar: a page that has them beside it opens them by itself. */
export function openLists(): void {
  if (chosen === 'yes') fold(false)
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
