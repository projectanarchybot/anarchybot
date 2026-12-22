import { takesDrop } from './drop'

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
  const events = new AbortController()
  const { signal } = events

  takesDrop(element, 'Files', (data) => add([...data.files]), signal)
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
