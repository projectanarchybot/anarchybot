/** Takes the files dropped on an element, or pasted anywhere inside it. */
export const takesFiles = (add: ((files: File[]) => void) | undefined) => (element: HTMLElement) => {
  if (!add) return
  const dragged = (data: DataTransfer | null) => data?.types.includes('Files') ?? false
  const leave = () => delete element.dataset.dropping
  const events = new AbortController()
  const { signal } = events

  element.addEventListener(
    'dragover',
    (event) => {
      if (!dragged(event.dataTransfer)) return
      event.preventDefault()
      element.dataset.dropping = ''
    },
    { signal },
  )
  element.addEventListener(
    'dragleave',
    ({ relatedTarget }) => {
      // Moving between the things inside is not leaving.
      if (!(relatedTarget instanceof Node && element.contains(relatedTarget))) leave()
    },
    { signal },
  )
  element.addEventListener(
    'drop',
    (event) => {
      if (!dragged(event.dataTransfer)) return
      event.preventDefault()
      leave()
      add([...(event.dataTransfer?.files ?? [])])
    },
    { signal },
  )
  element.addEventListener(
    'paste',
    (event) => {
      const files = [...(event.clipboardData?.files ?? [])]
      // Text is pasted as always.
      if (files.length === 0) return
      event.preventDefault()
      add(files)
    },
    { signal },
  )
  return () => events.abort()
}
