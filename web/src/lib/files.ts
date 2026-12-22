const carriesFiles = (data: DataTransfer | null) => data?.types.includes('Files') ?? false

/** A file let go where nothing takes it would be opened by the browser, which leaves the app. */
export function refuseStrayFiles(event: DragEvent): void {
  if (event.defaultPrevented || !carriesFiles(event.dataTransfer)) return
  event.preventDefault()
  if (event.type === 'dragover' && event.dataTransfer) event.dataTransfer.dropEffect = 'none'
}

/** Takes the files dropped on an element, or pasted anywhere inside it. */
export const takesFiles = (add: ((files: File[]) => void) | undefined) => (element: HTMLElement) => {
  if (!add) return
  const leave = () => delete element.dataset.dropping
  const events = new AbortController()
  const { signal } = events

  element.addEventListener(
    'dragover',
    (event) => {
      if (!carriesFiles(event.dataTransfer)) return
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
      if (!carriesFiles(event.dataTransfer)) return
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
