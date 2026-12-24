// A page left open over an update of the server still runs the old program. It is loaded again as
// soon as nothing would be lost by it, and says nothing of it.

import { ofTheTab } from './storage'

const EVERY_MS = 2000
/** Under which the tab keeps the version it was loaded again for, so as not to do it for ever. */
const KEY = 'renewed'
/** What is open over the page, or takes the microphone. */
const BUSY = 'dialog[open], :popover-open, [data-recording]'
const TYPED = 'textarea, input:not([type=checkbox], [type=radio], [type=range], [type=color], [type=hidden]), [contenteditable=""], [contenteditable=true]'

let waiting: ReturnType<typeof setInterval> | undefined

/** `wouldLose` says what the program holds that the screen does not show. */
export function renewWhenQuiet(version: string, wouldLose: () => boolean): void {
  if (ofTheTab.read(KEY) === version) return
  clearInterval(waiting)
  const attempt = () => {
    if (wouldLose() || onScreen()) return
    clearInterval(waiting)
    ofTheTab.write(KEY, version)
    location.reload()
  }
  waiting = setInterval(attempt, EVERY_MS)
  attempt()
}

const onScreen = (): boolean =>
  document.querySelector(BUSY) !== null ||
  [...document.querySelectorAll<HTMLInputElement>(TYPED)].some((field) => (field.value ?? field.textContent) !== '')
