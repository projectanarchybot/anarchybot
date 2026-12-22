/**
 * Shows a `<dialog>` over the page, with the focus on what asks for it, and gives the focus back
 * to where it was when the dialog leaves.
 */
export function modal(dialog: HTMLDialogElement): () => void {
  const opener = document.activeElement
  dialog.showModal()
  dialog.querySelector<HTMLElement>('[data-autofocus]')?.focus()
  return () => {
    dialog.close()
    if (opener instanceof HTMLElement) opener.focus({ preventScroll: true })
  }
}
