/** Only a secure page may write to the clipboard: elsewhere what copies is not shown. */
export const canCopy = 'clipboard' in navigator

/** `false` when the browser refused: what was to be copied stays on screen, to be selected. */
export const copy = (text: string): Promise<boolean> =>
  navigator.clipboard.writeText(text).then(
    () => true,
    () => false,
  )
