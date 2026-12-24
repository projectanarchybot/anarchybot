/** Puts a popover over the button that opens it, lined up with its left side. */
export function hangOver(menu: HTMLElement, opener: HTMLElement): void {
  const { top, left } = opener.getBoundingClientRect()
  menu.style.setProperty('--bottom', `${document.documentElement.clientHeight - top + 20}px`)
  menu.style.setProperty('--left', `${left - 10}px`)
}

/** Puts a popover under what opens it, lined up with its left side. */
export function hangFrom(menu: HTMLElement, opener: HTMLElement): void {
  const { bottom, left } = opener.getBoundingClientRect()
  menu.style.setProperty('--top', `${bottom + 26}px`)
  menu.style.setProperty('--left', `${Math.max(16, left - 16)}px`)
}

/** Puts a popover under the button that opens it, lined up with its right side. */
export function hangUnder(menu: HTMLElement, opener: HTMLElement): void {
  const { bottom, right } = opener.getBoundingClientRect()
  menu.style.setProperty('--top', `${bottom + 10}px`)
  menu.style.setProperty('--right', `${document.documentElement.clientWidth - right}px`)
}

/** Puts a popover at the right of another, level with its top, and no further than the window goes. */
export function hangBeside(menu: HTMLElement, other: HTMLElement, width: number): void {
  const { top, right } = other.getBoundingClientRect()
  menu.style.setProperty('--top', `${top}px`)
  menu.style.setProperty('--left', `${Math.min(right + 12, document.documentElement.clientWidth - width - 16)}px`)
}
