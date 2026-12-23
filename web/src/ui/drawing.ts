/**
 * How every icon is drawn, on a grid of 40: an object is solid with one dark piece, as the face of a
 * bot is, and a sign for something to do is a thick round line. `Icon.svelte` gives them colour.
 */

/**
 * In one colour the `piece` is cut out of `body`, never out of `parts`. Every outline runs clockwise,
 * so that nothing is cut when `Icon.svelte` colours it.
 */
export const object = (body: string, piece = '', mark = '', parts = ''): string =>
  `<svg viewBox="0 0 40 40" fill="currentColor"><path d="${parts}"/><path class="body" d="${body}${piece}"/><path class="piece" d="${piece}"/><path class="mark" d="${mark}"/></svg>`

export const sign = (line: string): string =>
  `<svg class="sign" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="4.4" stroke-linecap="round" stroke-linejoin="round"><path d="${line}"/></svg>`
