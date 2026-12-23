/**
 * How every icon is drawn, on a grid of 40: an object is solid with one dark piece, as the face of a
 * bot is, and a sign for something to do is a thick round line. `Icon.svelte` gives them colour.
 */

type Box = [x: number, y: number, width: number, height: number, r: number]

const box = (...[x, y, width, height, r]: Box): string =>
  `M${x + r} ${y}H${x + width - r}B${r} ${x + width} ${y + r}V${y + height - r}B${r} ${x + width - r} ${y + height}H${x + r}B${r} ${x} ${y + height - r}V${y + r}B${r} ${x + r} ${y}Z`

/**
 * Opens what is written short, which is what most of an icon is, so that the first load carries
 * less: `O x y r` a circle, `R x y width height r` a rounded box, `B r x y` a round corner to a point.
 */
const outline = (short: string): string =>
  short
    .replace(/O(\S+) (\S+) ([\d.]+)/g, (_, x: string, y: string, r: string) => box(+x - +r, +y - +r, +r * 2, +r * 2, +r))
    .replace(/R(\S+) (\S+) (\S+) (\S+) ([\d.]+)/g, (_, ...numbers: string[]) => box(...(numbers.slice(0, 5).map(Number) as Box)))
    .replace(/B([\d.]+)/g, 'A$1 $1 0 0 1')

/**
 * In one colour the `piece` is cut out of `body`, never out of `parts`. Every outline runs clockwise,
 * so that nothing is cut when `Icon.svelte` colours it.
 */
export const object = (body: string, piece = '', mark = '', parts = ''): string =>
  `<svg viewBox="0 0 40 40" fill="currentColor"><path d="${outline(parts)}"/><path class="body" d="${outline(body + piece)}"/><path class="piece" d="${outline(piece)}"/><path class="mark" d="${outline(mark)}"/></svg>`

export const sign = (line: string): string =>
  `<svg class="sign" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="4.4" stroke-linecap="round" stroke-linejoin="round"><path d="${outline(line)}"/></svg>`
