import { takesDrop } from '../lib/drop'

/** Things of one kind picked up with the mouse, and taken where they are let go. */
export function dragged(kind: string) {
  return {
    carry: (event: DragEvent, id: string) => event.dataTransfer?.setData(kind, id),
    takes: (take: (id: string) => void) => (element: HTMLElement) => {
      const events = new AbortController()
      takesDrop(element, kind, (data) => take(data.getData(kind)), events.signal)
      return () => events.abort()
    },
  }
}

export const { carry, takes: takesConversation } = dragged('application/x-anarchy-conversation')
