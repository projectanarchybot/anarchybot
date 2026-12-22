/** Puts a popover under the button that opens it, lined up with its right side. */
export function hangUnder(menu: HTMLElement, opener: HTMLElement): void {
  const { bottom, right } = opener.getBoundingClientRect()
  menu.style.setProperty('--top', `${bottom + 10}px`)
  menu.style.setProperty('--right', `${document.documentElement.clientWidth - right}px`)
}
