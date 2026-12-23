/**
 * Lets an element take what is dragged over it and is of a kind, until `signal` ends it. `over`
 * is told each time it moves there.
 */
export function takesDrop(
  element: HTMLElement,
  kind: string,
  take: (data: DataTransfer) => void,
  signal: AbortSignal,
  over?: (event: DragEvent) => void,
): void {
  const carries = (data: DataTransfer | null): data is DataTransfer => data?.types.includes(kind) ?? false
  const leave = () => delete element.dataset.dropping

  element.addEventListener(
    'dragover',
    (event) => {
      if (!carries(event.dataTransfer)) return
      event.preventDefault()
      // The innermost that takes it wins.
      event.stopPropagation()
      // Who follows the pointer draws the place itself; the others have the whole of them marked.
      if (over) over(event)
      else element.dataset.dropping = ''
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
      if (!carries(event.dataTransfer)) return
      event.preventDefault()
      event.stopPropagation()
      leave()
      take(event.dataTransfer)
    },
    { signal },
  )
}
