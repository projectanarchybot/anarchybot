// What two fingers on a picture or on a board say.
export type Point = { x: number; y: number }

export const apart = ([a, b]: Point[]): number => Math.hypot(a!.x - b!.x, a!.y - b!.y)

export const between = ([a, b]: Point[]): Point => ({ x: (a!.x + b!.x) / 2, y: (a!.y + b!.y) / 2 })

/** Where a view moves to when it is brought `ratio` times nearer, keeping the point `on` where it is. */
export const keeping = (view: Point, ratio: number, on: Point): Point => ({ x: on.x - (on.x - view.x) * ratio, y: on.y - (on.y - view.y) * ratio })
