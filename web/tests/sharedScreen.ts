/** A screen that is shared without the question only a person can answer. */
export function sharedScreen(refused: boolean) {
  navigator.mediaDevices.getDisplayMedia = async () => {
    if (refused) throw new DOMException('denied', 'NotAllowedError')
    const canvas = document.createElement('canvas')
    canvas.width = 800
    canvas.height = 600
    // A picture comes only of what is drawn.
    setInterval(() => canvas.getContext('2d')?.fillRect(0, 0, 800, 600), 50)
    return canvas.captureStream()
  }
}
