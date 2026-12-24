// The end of the opening: the empty ring of the logo grows out of the screen, with the app inside it at its real size
// and place. Nothing waits for it, and nothing depends on its end.

import { OPENING, reach, scene, STEPS, type Circle } from './motion'

let over = false

/** Takes the opening away at once, for a screen that has the logo in the same place. */
export function leave(): void {
  over = true
  document.getElementById('opening')?.remove()
}

/** Opens the app out of the logo. Only the first call does anything. */
export function openUp(): void {
  const opening = document.getElementById('opening')
  if (!opening || over) return
  over = true
  // Not drawn where the tab had been opened already.
  if (getComputedStyle(opening).display === 'none') opening.remove()
  else void play(opening).finished.then(() => opening.remove())
}

/** Where a circle of the logo is on the screen. A ball that is growing still has its centre there. */
function circle(element: HTMLElement): Circle {
  const { left, top, width, height } = element.getBoundingClientRect()
  return { x: left + width / 2, y: top + height / 2, r: parseFloat(getComputedStyle(element).width) / 2 }
}

function play(opening: HTMLElement): Animation {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
    return opening.animate({ opacity: 0 }, { duration: OPENING.fade, fill: 'forwards' })
  }
  const [ink, cover, ring, ...balls] = opening.children as HTMLCollectionOf<HTMLElement>
  const from = circle(ring!)
  const spots = balls.map(circle)
  const { clientWidth: width, clientHeight: height } = opening
  const far = reach(from, width, height)
  const line = parseFloat(getComputedStyle(ring!).borderTopWidth)
  const scenes = Array.from({ length: STEPS + 1 }, (_, step) => scene(from, line, spots, far, step / STEPS))
  const run = (element: HTMLElement, frames: Keyframe[]) => element.animate(frames, { duration: OPENING.duration, fill: 'forwards' })
  /** The whole screen but a circle around the ring. */
  const around = (radius: number) =>
    `path(evenodd, "M0 0H${width}V${height}H0ZM${from.x - radius} ${from.y}a${radius} ${radius} 0 1 0 ${2 * radius} 0a${radius} ${radius} 0 1 0 ${-2 * radius} 0Z")`

  balls.forEach((ball, index) => {
    const spot = spots[index]!
    // One that was growing goes back to its size as it leaves.
    const grown = new DOMMatrixReadOnly(getComputedStyle(ball).transform).a - 1
    ball.style.animation = 'none'
    run(
      ball,
      scenes.map(({ balls }, step) => {
        const { angle, distance } = balls[index]!
        const size = 1 + grown * Math.max(0, 1 - (4 * step) / STEPS)
        // Turned about the ring: between two steps it goes by an arc, where a straight way would cut into the ring.
        const orbit = `rotate(${angle}rad) translate(${distance}px) rotate(${-angle}rad)`
        return { transform: `translate(${from.x - spot.x}px, ${from.y - spot.y}px) ${orbit} scale(${size})` }
      }),
    )
  })
  // From here on the line of the ring is what is between the two layers.
  ring!.remove()
  run(ink!, scenes.map(({ radius, line }) => ({ clipPath: around(radius - line) })))
  return run(cover!, scenes.map(({ radius }) => ({ clipPath: around(radius) })))
}
