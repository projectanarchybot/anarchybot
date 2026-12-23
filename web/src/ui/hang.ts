/** Puts a popover under the button that opens it, lined up with its right side. */
export function hangUnder(menu: HTMLElement, opener: HTMLElement): void {
  const { bottom, right } = opener.getBoundingClientRect()
  menu.style.setProperty('--top', `${bottom + 10}px`)
  menu.style.setProperty('--right', `${document.documentElement.clientWidth - right}px`)
}

/** Puts a popover over the button that opens it, lined up with its left side, as at the foot of a page. */
export function hangOver(menu: HTMLElement, opener: HTMLElement): void {
  // A phone has it as a sheet from below, where nothing is to be placed.
  if (matchMedia('(width < 820px)').matches) return
  const { top, left } = opener.getBoundingClientRect()
  menu.style.setProperty('--top', `${top - 10}px`)
  menu.style.setProperty('--left', `${left}px`)
  menu.style.translate = '0 -100%'
  menu.style.maxHeight = 'none'
}
