/**
 * A menu that is only built once asked for opens as it arrives. `held`: a held finger asked for it,
 * and there is no button to press.
 */
export function openOnArrival(held: boolean, open: () => void, own: HTMLElement | undefined): void {
  if (held) return open()
  // Pressed, not shown: the menu then comes after its button for the keyboard.
  const button = own?.querySelector<HTMLButtonElement>('button[popovertarget]')
  button?.focus({ preventScroll: true })
  button?.click()
}
